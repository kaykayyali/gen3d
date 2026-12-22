#!/bin/bash
# studio.sh [--bake scene.json|-] [--exact-uv] [--preview] <model.glb> <out_dir> [close-up names] [shots.json]
# Review pictures (studio.py) on another machine: six sides, close-ups, every join from two sides, big faces square-on
# and on a UV grid; then sheet.png, sheet_close.png, sheet_joins.png, sheet_faces.png and sheet_uv.png. shots.json holds
# points to see as joins and cameras of your own (studio.py says how). Every picture is stamped: BAKED and its map size, or PREVIEW. A picture more than 30% near-black
# fails the run (HaBB's NAGER-RETRO-018/019: a dark render hides what it should show). A model is shown only once baked (bake.py marks it): --bake bakes it here first (scene for the
# finishes, or - for the defaults); --preview renders an unbaked model.
# --exact-uv bakes with the original, slower UV packing, for a picture-perfect model; without it the bake warns.
# LOOK_HOST: ssh name; LOOK_IMAGE: container with /opt/blender/blender (review/Dockerfile: with the AMD runtime, so that
# Cycles renders on the Radeon of beelink-black; without it, or without a card, on the CPU).
set -e
HERE=$(cd "$(dirname "$0")" && pwd); BAKE=""; PREVIEW=""; EXACT=""; ARGS=()
while [ $# -gt 0 ]; do case "$1" in --bake) BAKE="$2"; shift 2;; --exact-uv) EXACT=--exact-uv; shift;; --preview) PREVIEW=1; shift;; *) ARGS+=("$1"); shift;; esac; done
set -- "${ARGS[@]}"
[ -n "$2" ] || { echo "use: studio.sh [--bake scene.json|-] [--exact-uv] [--preview] <model.glb> <out_dir> [close-up names] [shots.json]" >&2; exit 2; }
M="$1"; mkdir -p "$2"
rm -f "$2"/{front,back,left,right,top,bottom}.png "$2"/{close,join,face,uv,sheet}*.png   # an older run's pictures are not this model's
if [ -n "$BAKE" ]; then
  python "$HERE/bake.py" "$BAKE" "$M" "$2/baked.glb" --keep "$2/bake" $EXACT > "$2/bake.json" || { cat "$2/bake.json" >&2; exit 1; }
  M="$2/baked.glb"
fi
BAKED=$(python - "$M" <<'PY'
import json, struct, sys
b = open(sys.argv[1], "rb").read(); n = struct.unpack("<I", b[12:16])[0]
x = json.loads(b[20:20 + n]).get("asset", {}).get("extras", {})
print(f"BAKED {x['baked_size']}" if x.get("baked") and x.get("baked_size") else "")
PY
)
if [ -z "$BAKED" ] && [ -z "$PREVIEW" ]; then
  echo "$M is not baked, so it is not shown as a result. Bake and render: studio.sh --bake <scene.json|-> $M $2" >&2
  echo "For a shape-only look, --preview stamps every picture PREVIEW - not baked." >&2
  exit 1
fi
H=${LOOK_HOST:?}; I=${LOOK_IMAGE:?}; D=scratch/gen3d/studio_$$_$RANDOM
ssh -o BatchMode=yes $H "mkdir -p ~/$D"
trap 'ssh -o BatchMode=yes $H "rm -r ~/$D"' EXIT
scp -q -o BatchMode=yes "$M" $H:$D/model.glb; scp -q -o BatchMode=yes "$HERE/studio.py" $H:$D/
J=""; if [ -n "$4" ]; then scp -q -o BatchMode=yes "$4" $H:$D/shots.json; J=/r/shots.json; fi
ssh -o BatchMode=yes $H "cd ~/$D && G=\$(if [ -e /dev/kfd ]; then echo --device /dev/kfd --device /dev/dri/renderD128 --group-add \$(stat -c %g /dev/kfd) -e HOME=/tmp; fi); sudo -n docker run --rm \$G --network none --user 1000:1000 --cpus 12 --memory 8g -v \$PWD:/r --entrypoint /opt/blender/blender $I -b --python /r/studio.py -- /r/model.glb /r '$3' $J 2>&1 | grep -E 'STUDIO|Error|Traceback' | grep -v CUEW || true"
scp -q -o BatchMode=yes "$H:$D/*.png" "$2/"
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
    g.rectangle([0, 0, w + 40, 60], fill=(20, 110, 50) if stamp.startswith("BAKED") else (170, 20, 20)); g.text((20, 6), stamp, fill=(255, 255, 255), font=font)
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
