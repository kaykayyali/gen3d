#!/bin/bash
# studio.sh <model.glb> <out_dir> [close-up names] : review pictures (studio.py) on another machine, then one contact sheet, sheet.png.
# LOOK_HOST: ssh name; LOOK_IMAGE: container with /opt/blender/blender.
set -e
H=${LOOK_HOST:?}; I=${LOOK_IMAGE:?}; D=scratch/harness3d/studio_$$_$RANDOM; HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"; ssh -o BatchMode=yes $H "mkdir -p ~/$D"
trap 'ssh -o BatchMode=yes $H "rm -r ~/$D"' EXIT
scp -q -o BatchMode=yes "$1" $H:$D/model.glb; scp -q -o BatchMode=yes "$HERE/studio.py" $H:$D/
ssh -o BatchMode=yes $H "cd ~/$D && sudo -n docker run --rm --network none --user 1000:1000 --cpus 12 --memory 8g -v \$PWD:/r --entrypoint /opt/blender/blender $I -b --python /r/studio.py -- /r/model.glb /r '$3' 2>&1 | grep -E 'Error|Traceback' || true"
scp -q -o BatchMode=yes "$H:$D/*.png" "$2/"
python - "$2" <<'EOF'
import sys, pathlib
from PIL import Image
d = pathlib.Path(sys.argv[1]); names = ["front", "back", "left", "right", "top", "bottom"]
ims = [Image.open(d / f"{n}.png").convert("RGB") for n in names if (d / f"{n}.png").exists()]
w, h = ims[0].size; s = Image.new("RGB", (3 * w, 2 * h), (40, 40, 40))
for i, im in enumerate(ims): s.paste(im, ((i % 3) * w, (i // 3) * h))
s.resize((3 * w // 2, h)).save(d / "sheet.png")
EOF
