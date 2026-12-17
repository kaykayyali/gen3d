"""A local model designs an object from a plain brief, with the generators only. The harness keeps the plan, the scene and the checks; the model sees one
group at a time in a fresh conversation (D-4). One conversation is the director, who plans; the others are workers, and with --workers 2 two of them run at once,
one per card. All start with the same two messages, so each card reads them once. Nothing here knows what is being made.
  python design.py brief.txt out_dir --gen3d path/to/gen3d --url http://host/v1 --model qwen38 [--seed 1]"""
import argparse
import json
import re
import subprocess
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("brief"); ap.add_argument("out"); ap.add_argument("--gen3d", required=True); ap.add_argument("--url", required=True)
ap.add_argument("--model", required=True); ap.add_argument("--seed", type=int, default=1); ap.add_argument("--replies", type=int, default=6); ap.add_argument("--workers", type=int, default=1)
A = ap.parse_args()
OUT = Path(A.out); OUT.mkdir(parents=True, exist_ok=True)
BRIEF = Path(A.brief).read_text(encoding="utf-8").strip()
ST = {"replies": 0, "tokens": 0, "thinking": 0, "prompt": 0, "cached": 0, "refused": 0}
T0 = time.time()
LOCK = threading.Lock()


def gen3d(*a, stdin=None):
    return json.loads(subprocess.run([A.gen3d, *a], input=stdin, capture_output=True, text=True, encoding="utf-8").stdout)


MANUAL = "\n".join(json.dumps(gen3d("params", g), ensure_ascii=False) for g in ("case", "plate", "turned", "run", "scene"))
SYSTEM = f"""You are a 3D designer. You make objects only by calling generators; they do all geometry. Units are mm, z is up, the floor is z = 0, the front faces -y.

THE GENERATORS
{MANUAL}

HOW TO BUILD WELL
- Stack generators. Every item offers sites; put the next item on a site with `to` and `pos`, then things on that item's own sites: a holder on a wall, a lamp on the holder.
  You need no coordinates for this, it always touches, and you are told when there is no room. Use `at` only when no site will do.
- On a standing wall pos [0, 0] is the lower left seen from outside, [1, 1] the upper right. Inside the case things stand on box.inside_floor; first put a deck or a base there,
  then build the machine on its top.
- Runs (neon, pipes, cables) take points on sites; they are led round corners and get their mounts by themselves. A cable plugs into both ends with `into`.
- A turned piece lies along x with turn [0, 90, 0], along y with turn [90, 0, 0].
- Detail is made of many small items: use grid for keys, lights, screws, cells. Layer: big shape, panel on it, parts on the panel, small lights on those.
- Materials with glow are light sources: strength 1.5 to 4 reads as coloured light, more washes out to white. Use few glow colours, and dark or metal parts between them."""


def ask(messages, tool, think, seed):
    b = {"model": A.model, "messages": messages, "tools": [tool], "temperature": 0.6, "top_p": 0.95, "seed": seed, "max_tokens": think + 14000, "reasoning_budget_tokens": think,
         "strata_prefix": {"messages": 2}}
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
    return "Made, and everything holds. Where the new items are (lowest corner to highest, mm):\n" + "\n".join(rows) + ("\nNew sites (mm): " + ", ".join(mine[:60]) if mine else "")


PLAN = {"type": "function", "function": {"name": "save_plan", "description": "Save the design.", "parameters": {"type": "object", "required": ["idea", "materials", "first", "groups"], "properties": {
    "idea": {"type": "string", "description": "the look in a few sentences: shapes, colours, where the light is"},
    "materials": {"type": "object", "description": "{name: {color, metallic, roughness} or {glow, strength}}, 8 to 14 of them", "additionalProperties": True},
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

ITEMS, log = [first], []


def work(job):
    gi, g = job
    with LOCK:
        items = list(ITEMS)                                           # what is there when this worker starts
    have = make({"materials": plan["materials"], "items": items})
    tag = re.sub(r"\W+", "_", g["name"].lower()).strip("_")[:24]
    txt = (f"STEP: make the group \"{g['name']}\" and nothing else.\n{g['what']}\n\nThe idea of the whole: {plan['idea']}\nAll groups: " + "; ".join(f"{x['name']}" for x in plan["groups"]) +
           (f"\nBeing made by someone else right now or later, so leave room: " + "; ".join(f"{x['name']}: {x['what'][:260]}" for x in plan["groups"][gi + 1:gi + A.workers]) if A.workers > 1 else "") +
           f"\nMaterials you can use: {json.dumps(plan['materials'])}\nThe main item \"{first['name']}\" ({first['gen']}): {json.dumps(first['spec'])}; measured: {json.dumps(facts)}\nAlready there (name: lowest to highest corner, mm):\n" +
           "\n".join(f"{r['name']}: {r['box'][0]} to {r['box'][1]}" for r in have["items"]) +
           "\nSites you can build on (width x height, mm): " + ", ".join(f"{k} {v[0]:.0f}x{v[1]:.0f}" for k, v in sorted(have["sites"].items()) if v[0] * v[1] > 300 and not re.search(r"[0-9]+\\.", k)) +
           f"\n\nCall add_items with all items of this group; be generous with detail, 8 to 30 items, and use repeat. Start names with \"{tag}_\". You get {A.replies} replies; each call replaces the group. When it looks right, answer with one sentence.")
    ms, best, best_notes, tried = base + [{"role": "user", "content": txt}], None, 99, None
    for k in range(A.replies):
        m = ask(ms, ADD, 5000, 100 * A.seed + 10 * (gi + 1) + k); ms.append(m)
        if not m.get("tool_calls"):
            if best is not None:
                break
            ms.append({"role": "user", "content": "Call add_items."}); continue
        for c in m["tool_calls"]:
            try:
                new = args_of(c)["items"]
                taken = {i["name"] for i in items}
                for i in new:
                    if i["name"] in taken:
                        i["name"] = f"{tag}_{i['name']}"
                tried = new
                r = make({"materials": plan["materials"], "items": items + new})
            except Exception as e:  # noqa: BLE001
                new, r = None, {"ok": False, "errors": [f"cannot read that: {type(e).__name__} {e}"]}
            if r["ok"]:
                t = look(r, [i["name"] for i in new])
                best, best_notes = new, 0
            else:
                ST["refused"] += 1
                t = "Refused, nothing was added:\n" + "\n".join(r["errors"])[:2500]
            ms.append({"role": "tool", "tool_call_id": c["id"], "content": t[:6000]})
    if best is None and tried:                                        # keep what holds, one item at a time
        best = []
        for x in tried:
            try:
                if make({"materials": plan["materials"], "items": items + best + [x]})["ok"]:
                    best.append(x)
            except Exception:  # noqa: BLE001
                pass
        best_notes = len(tried) - len(best)
    re_name = {x["name"]: f"{tag}_{x['name']}" for x in best or [] if not x["name"].startswith(tag)}    # two workers may pick the same name
    for x in best or []:
        x["name"] = re_name.get(x["name"], x["name"])
        for key in ("to", "snap", "on"):
            if isinstance(x.get(key), str):
                h, _, t = x[key].partition("."); x[key] = re_name.get(h, h) + ("." + t if t else "")
        if isinstance(x.get("mount"), dict) and x["mount"].get("to") in re_name:
            x["mount"]["to"] = re_name[x["mount"]["to"]]
        for q in (x["spec"].get("points") or []) if isinstance(x.get("spec"), dict) else []:
            for key in ("to", "into", "on", "port"):
                if isinstance(q, dict) and isinstance(q.get(key), str):
                    h, _, t = q[key].partition("."); q[key] = re_name.get(h, h) + ("." + t if t else "")
    with LOCK:
        ITEMS.extend(best or [])
        if not make({"materials": plan["materials"], "items": ITEMS})["ok"]:      # the other worker took the same room meanwhile
            good = ITEMS[:len(ITEMS) - len(best or [])]
            for x in best or []:
                if make({"materials": plan["materials"], "items": good + [x]})["ok"]:
                    good.append(x)
            best_notes = len(ITEMS) - len(good); ITEMS[:] = good
        n = len(list(OUT.glob("stage_*.glb"))) + 1
        make({"materials": plan["materials"], "items": ITEMS}, OUT / f"stage_{n:02d}.glb")      # a model after every group, to watch it grow
    log.append({"group": g["name"], "items": len(best or []), "replies": k + 1, "notes_left": best_notes if best else None})
    (OUT / f"talk_{gi}_{tag}.json").write_text(json.dumps(ms[2:], indent=1, ensure_ascii=False), encoding="utf-8")
    print(f"  {g['name']}: {len(best or [])} items, {k + 1} replies, dropped {best_notes if best else 'all'}, {(time.time() - T0) / 60:.1f} min", flush=True)


with ThreadPoolExecutor(A.workers) as ex:
    list(ex.map(work, enumerate(plan["groups"])))
items = ITEMS

scene = {"materials": plan["materials"], "items": items}
(OUT / "scene.json").write_text(json.dumps(scene, indent=1, ensure_ascii=False), encoding="utf-8")
r = make(scene, OUT / "box.glb")
print(f"done: {len(items)} generator calls, {r.get('parts')} solids, {r.get('triangles')} triangles | {ST['replies']} replies, {ST['refused']} refused, {ST['tokens']} tokens "
      f"({100 * ST['thinking'] // max(1, ST['tokens'])} % thinking), {100 * ST['cached'] // max(1, ST['prompt'])} % of the prompt from cache, {(time.time() - T0) / 60:.1f} minutes")
