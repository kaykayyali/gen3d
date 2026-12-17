#!/bin/bash
# look.sh <model.glb> <out_dir> <names> : runs look.py in a Blender container on another machine and brings the pictures back.
# LOOK_HOST: ssh name; LOOK_IMAGE: container with /opt/blender/blender.
set -e
H=${LOOK_HOST:?}; I=${LOOK_IMAGE:?}; D=scratch/harness3d/look_$$_$RANDOM; HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"; ssh -o BatchMode=yes $H "mkdir -p ~/$D"
trap 'ssh -o BatchMode=yes $H "rm -r ~/$D"' EXIT
scp -q -o BatchMode=yes "$1" $H:$D/model.glb; scp -q -o BatchMode=yes "$HERE/look.py" $H:$D/
ssh -o BatchMode=yes $H "cd ~/$D && sudo -n docker run --rm --network none --user 1000:1000 --cpus 8 --memory 6g -v \$PWD:/r --entrypoint /opt/blender/blender $I -b --python /r/look.py -- /r/model.glb /r '$3' 2>&1 | grep -E 'Error|Traceback' || true"
scp -q -o BatchMode=yes "$H:$D/*.png" "$2/"
