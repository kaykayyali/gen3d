#!/bin/bash
# room.sh <room.glb> <out_dir> [views] : pictures of a generated room (room.py): cut, eye1..eye4; default cut,eye1,eye3.
# Every picture is stamped BAKED or PREVIEW. blender.sh says where it renders.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
bash "$HERE/blender.sh" room.py "$1" "$2" "$3"
python - "$1" "$2" "${3:-cut,eye1,eye3}" <<'PY'
import json, struct, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
b = open(sys.argv[1], "rb").read(); x = json.loads(b[20:20 + struct.unpack("<I", b[12:16])[0]]).get("asset", {}).get("extras", {})
stamp = f"BAKED {x['baked_size']}" if x.get("baked") else "PREVIEW - not baked"
try: font = ImageFont.truetype("arialbd.ttf", 26)
except OSError: font = ImageFont.load_default()
for v in sys.argv[3].split(","):
    p = Path(sys.argv[2]) / f"{v}.png"; im = Image.open(p).convert("RGB"); g = ImageDraw.Draw(im); w = g.textlength(stamp, font=font)
    g.rectangle([0, 0, w + 24, 38], fill=(20, 110, 50) if x.get("baked") else (170, 20, 20)); g.text((12, 4), stamp, fill=(255, 255, 255), font=font); im.save(p)
PY
