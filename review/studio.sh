#!/bin/bash
# studio.sh [--bake scene.json|-] [--size N] [--worn X] [--cpu-bake] [--exact-uv] [--full-check] [--no-cache] [--preview] [--room pale|dark|auto|studio|night] <model.glb> <out_dir> [close-up names] [shots.json]
# Review pictures (studio.py): six sides, close-ups, every join from two sides, big faces square-on
# and on a UV grid; then sheet.png, sheet_close.png, sheet_joins.png, sheet_faces.png and sheet_uv.png. shots.json holds
# points to see as joins and cameras of your own (studio.py says how). Every picture is stamped: BAKED and its map size, or PREVIEW. A picture more than 30% near-black
# fails the run (HaBB's NAGER-RETRO-018/019: a dark render hides what it should show). A model is shown only once baked (bake.py marks it): --bake bakes it here first (scene for the
# finishes, or - for the defaults); --preview renders an unbaked model.
# --exact-uv bakes with the original, slower UV packing, for a picture-perfect model; without it the bake warns.
# --size N passes map size (1024/2048/4096) to bake.py; --worn X overrides wear (0..1); --cpu-bake sets TC_CPU_BAKE=1; --no-cache bypasses stage cache.
# --full-check also proves the mesh before the bake, slowly: for a new or changed generator, not for every model it makes.
# --room: the light of the soft pictures. pale (the default) is even, for shapes and paint; dark is a dark room with bright lamps, for
# bare metal and glass; auto takes dark when over a tenth of the surface is one of these. The square-on faces are lit the same in every room.
# blender.sh says where it renders: on a graphics card, of this machine unless LOOK_HOST names another.
set -e
HERE=$(cd "$(dirname "$0")" && pwd); BAKE=""; PREVIEW=""; EXACT=""; FULL=""; NOCACHE=""; SIZE=""; WORN=""; CPU_BAKE=""; ROOM=pale; ARGS=()
while [ $# -gt 0 ]; do case "$1" in --bake) BAKE="$2"; shift 2;; --size) SIZE="--size $2"; shift 2;; --worn) WORN="--worn $2"; shift 2;; --cpu-bake) CPU_BAKE=1; shift;; --exact-uv) EXACT=--exact-uv; shift;; --full-check) FULL=--full-check; shift;; --no-cache) NOCACHE=--no-cache; shift;; --preview) PREVIEW=1; shift;; --room) ROOM="$2"; shift 2;; *) ARGS+=("$1"); shift;; esac; done
set -- "${ARGS[@]}"
case "$ROOM" in pale|dark|auto|studio|night) ;; *) echo "--room is pale, dark, auto, studio or night" >&2; exit 2;; esac
[ -n "$2" ] || { echo "use: studio.sh [--bake scene.json|-] [--size N] [--worn X] [--cpu-bake] [--exact-uv] [--full-check] [--no-cache] [--preview] [--room pale|dark|auto|studio|night] <model.glb> <out_dir> [close-up names] [shots.json]" >&2; exit 2; }
M="$1"; mkdir -p "$2"
has_prev_sheets=0
for f in "$2"/sheet*.png; do [ -f "$f" ] && has_prev_sheets=1 && break; done
if [ "$has_prev_sheets" = 1 ]; then
  rm -rf "$2/prev" && mkdir -p "$2/prev"
  mv -f "$2"/sheet*.png "$2/prev/"
fi
rm -f "$2"/{front,back,left,right,top,bottom}.png "$2"/{close,join,face,uv,sheet}*.png   # an older run's pictures are not this model's
if [ -n "$BAKE" ]; then
  [ -f "$2/bake.json" ] && mv -f "$2/bake.json" "$2/bake.prev.json"
  rm -f "$2"/bake.json.tmp
  if [ -n "$CPU_BAKE" ]; then
    TC_CPU_BAKE=1 python "$HERE/bake.py" "$BAKE" "$M" "$2/baked.glb" --keep "$2/bake" --report "$2/bake.json" $SIZE $WORN $EXACT $FULL $NOCACHE > /dev/null || { [ -f "$2/bake.json" ] && cat "$2/bake.json" >&2; exit 1; }
  else
    python "$HERE/bake.py" "$BAKE" "$M" "$2/baked.glb" --keep "$2/bake" --report "$2/bake.json" $SIZE $WORN $EXACT $FULL $NOCACHE > /dev/null || { [ -f "$2/bake.json" ] && cat "$2/bake.json" >&2; exit 1; }
  fi
  M="$2/baked.glb"
fi
BAKED=$(python - "$M" <<'PY'
import json, struct, sys
b = open(sys.argv[1], "rb").read(); n = struct.unpack("<I", b[12:16])[0]
x = json.loads(b[20:20 + n]).get("asset", {}).get("extras", {})
if x.get("baked") and x.get("baked_size"): print(f"BAKED {x['baked_size']}")
elif x.get("atlas") and x.get("atlas_size"): print(f"ATLAS {x['atlas_size']}")
else: print("")
PY
)
if [ -z "$BAKED" ] && [ -z "$PREVIEW" ]; then
  echo "$M is not baked (or atlas-packed), so it is not shown as a result. Bake and render: studio.sh --bake <scene.json|-> $M $2" >&2
  echo "For a shape-only look, --preview stamps every picture PREVIEW - not baked." >&2
  exit 1
fi
bash "$HERE/blender.sh" studio.py "$M" "$2" "$3" "$4" "room=$ROOM"
python - "$2" "${BAKED:-PREVIEW - not baked}" <<'PY'
import sys, pathlib
from PIL import Image, ImageDraw, ImageFont
d, stamp = pathlib.Path(sys.argv[1]), sys.argv[2]
try: font = ImageFont.truetype("arialbd.ttf", 44)
except OSError: font = ImageFont.load_default()
pics = sorted(p for p in d.glob("*.png") if not p.name.startswith("sheet"))
# near-black share of every picture
dark = {}
for p in pics:
    g = Image.open(p).convert("L").resize((200, 150)); px = list(g.getdata())
    share = sum(v < 10 for v in px) / len(px)
    if share > 0.30: dark[p.name] = round(share, 2)
# the stamp goes on every picture, so one without it did not come from here
for p in pics:
    im = Image.open(p).convert("RGB"); g = ImageDraw.Draw(im); w = g.textlength(stamp, font=font)
    fill = (20, 110, 50) if stamp.startswith("BAKED") else ((20, 85, 145) if stamp.startswith("ATLAS") else (170, 20, 20))
    g.rectangle([0, 0, w + 40, 60], fill=fill); g.text((20, 6), stamp, fill=(255, 255, 255), font=font)
    im.save(p)
def sheet(names, out, cols):
    ims = [Image.open(d / f"{n}.png").convert("RGB") for n in names if (d / f"{n}.png").exists()]
    if not ims: return
    w, h = ims[0].size; rows = (len(ims) + cols - 1) // cols
    s = Image.new("RGB", (cols * w, rows * h), (40, 40, 40))
    for i, im in enumerate(ims): s.paste(im, ((i % cols) * w, (i // cols) * h))
    s.resize((cols * w // 2, rows * h // 2)).save(d / out)
sheet(["front", "back", "left", "right", "top", "bottom"], "sheet.png", 3)
# every join from both sides, a and b next to each other
joins = sorted({p.stem.rsplit("_", 1)[0] for p in d.glob("join_*_a.png")}, key=lambda s: int(s.split("_")[1]))
sheet([f"{j}_{t}" for j in joins for t in "ab"], "sheet_joins.png", 4)
sheet(sorted(p.stem for p in d.glob("close_*.png")), "sheet_close.png", 3)
faces = sorted((p.stem for p in d.glob("face_*.png")), key=lambda s: int(s.split("_")[1]))
sheet(faces, "sheet_faces.png", 3); sheet(["uv_" + f.split("_")[1] for f in faces], "sheet_uv.png", 3)
if dark:
    print("dark pictures (over 30% near-black): " + ", ".join(f"{k} {v}" for k, v in dark.items()), file=sys.stderr); sys.exit(3)
PY
