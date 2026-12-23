#!/bin/bash
# blender.sh <script.py> <model.glb> <out_dir> [names] [shots.json] [one more word for the script, such as room=dark] : runs a review script in Blender on a graphics card
# (render_device.py) and leaves its pictures in out_dir.
# LOOK_HOST: an ssh host to render on, which the project that uses gen3d chooses; unset, this machine's own Blender
# (BLENDER, else the newest installed). No machine is named in this repo.
# LOOK_IMAGE: the container there; h3d-parts-gpu unless set (Dockerfile: Blender with the AMD runtime).
set -e
HERE=$(cd "$(dirname "$0")" && pwd); H=${LOOK_HOST:-here}; I=${LOOK_IMAGE:-h3d-parts-gpu}
S=$1; M=$2; O=$3; N=$4; J=$5; W=$6; keep="grep -E RENDER|Error:|Traceback"; mkdir -p "$O"
if [ "$H" = here ]; then
  B=${BLENDER:-$(command -v blender || ls -d "/c/Program Files/Blender Foundation/"*/blender.exe 2>/dev/null | sort -V | tail -1)}
  [ -n "$B" ] || { echo "no Blender on this machine: set BLENDER, or LOOK_HOST to a machine that has it" >&2; exit 2; }
  # Blender on Windows takes a relative output folder from the top of the drive
  full() { local p; p=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); command -v cygpath >/dev/null && cygpath -m "$p" || echo "$p"; }
  "$B" -b --factory-startup --python "$(full "$HERE/$S")" -- "$(full "$M")" "$(full "$O")" "$N" ${J:+"$(full "$J")"} ${W:+"$W"} 2>&1 | $keep || true
  ls "$O"/*.png >/dev/null 2>&1 || { echo "Blender wrote no pictures in $O" >&2; exit 1; }
  exit 0
fi
D=scratch/gen3d/look_$$_$RANDOM; R="ssh -o BatchMode=yes $H"
$R "mkdir -p ~/$D"; trap '$R "rm -r ~/$D"' EXIT
scp -q -o BatchMode=yes "$HERE/$S" "$HERE/render_device.py" $H:$D/; scp -q -o BatchMode=yes "$M" $H:$D/model.glb
A=""; if [ -n "$J" ]; then scp -q -o BatchMode=yes "$J" $H:$D/shots.json; A=/r/shots.json; fi
$R "cd ~/$D && G=\$(if [ -e /dev/kfd ]; then echo --device /dev/kfd --device /dev/dri/renderD128 --group-add \$(stat -c %g /dev/kfd) -e HOME=/tmp; fi); sudo -n docker run --rm \$G --network none --user 1000:1000 --cpus 12 --memory 8g -v \$PWD:/r --entrypoint /opt/blender/blender $I -b --python /r/$S -- /r/model.glb /r '$N' $A $W 2>&1 | grep -E 'RENDER|Error:|Traceback' || true"
scp -q -o BatchMode=yes "$H:$D/*.png" "$O/"
