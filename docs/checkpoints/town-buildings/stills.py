"""The textured EEVEE stills of the town buildings: scripts/blender/lib/still.py with its cameras moved to the
middle of a piece whose origin is on its front wall, and the manifest entries read from handback/ until they land.

    "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-buildings/stills.py -- <out dir>
"""
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "scripts/blender"))

from mathutils import Vector  # noqa: E402

from lib import still  # noqa: E402

pieces, sets = still.load()
for p in json.loads("[" + (HERE / "handback/manifest-entries.json.txt").read_text() + "]"):
    pieces.setdefault(p["id"], p)
still.load = lambda: (pieces, sets)
base = still.camera_pose


def camera_pose(view, size, height):
    loc, look = base(view, size * 1.25, height * 0.8)
    mid = Vector((-2.7, 0.0, 0.5))
    return loc + mid, look + mid


still.camera_pose = camera_pose
for piece in ("town_house", "town_shop"):
    still.main(piece, sys.argv[-1])
