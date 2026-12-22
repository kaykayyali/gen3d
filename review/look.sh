#!/bin/bash
# look.sh <model.glb> <out_dir> <names> : runs look.py in Blender (blender.sh says where) and brings the pictures back.
exec bash "$(dirname "$0")/blender.sh" look.py "$1" "$2" "$3"
