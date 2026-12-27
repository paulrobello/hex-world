"""EEVEE stills of each variant beside its original (evidence only; the owner judges the engine shots), slots
bound by scripts/blender/lib/still.py. Manifest entries come from handback/ until they land.

    "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-variants/stills.py -- <out dir> [stage]

`stage` reads the GLBs and masks in target/kit-stage, for a draft."""
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts/blender"))

import bpy  # noqa: E402
from mathutils import Vector  # noqa: E402

from lib import still  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:]
out, stage = pathlib.Path(args[0]).resolve(), "stage" in args[1:]
pieces, sets = still.load()
new = json.loads("[" + (HERE / "handback/manifest-entries.json.txt").read_text() + "]")
for p in new:
    if stage:
        p["glb"] = f"../../target/kit-stage/{p['id']}/{p['id']}.glb"
        p["maps"] = {"masks": f"../../target/kit-stage/{p['id']}/{p['id']}.masks"}
    pieces[p["id"]] = p
# (name, [(piece, y)], camera, look-at); the buildings face +x.
SHOTS = [
    ("houses", [("town_house", -3.7), ("town_house_mirror", 3.7)], (19, 0, 4.2), (0, 0, 4.3)),
    ("shops", [("town_shop_sage", -5.6), ("town_shop", 0), ("town_shop_cream", 5.6)], (20, 0, 3.6), (0, 0, 4.2)),
    ("sage-front", [("town_shop_sage", 0)], (5.6, -1.2, 1.7), (0, 0, 1.75)),
    ("cream-front", [("town_shop_cream", 0)], (5.6, -1.2, 1.7), (0, 0, 1.75)),
    ("backs", [("town_shop_cream", 5.6), ("town_shop_sage", 0), ("town_house_mirror", -6.3)], (-20, 9, 8), (-2, 0, 3)),
    ("three-quarter", [("town_shop_cream", 6.6), ("town_shop_sage", 0), ("town_house_mirror", -7.2)], (17, -13, 8), (-1, 0, 3.4)),
]
for name, row, eye, look in SHOTS:
    scn, cam = still.scene_setup()
    bg = next(n for n in still_nodes if n.type == "BACKGROUND") if (still_nodes := scn.world.node_tree and scn.world.node_tree.nodes) else None
    if bg:
        bg.inputs["Color"].default_value = (*still.SKY_COLOR, 1.0)
    for piece, y in row:
        still.place(piece, pieces, sets, (0, y, 0))
    cam.location = eye
    cam.rotation_euler = (Vector(look) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    scn.render.image_settings.file_format = "JPEG"
    scn.render.image_settings.quality = 88
    scn.render.filepath = str(out / f"{name}.jpg")
    bpy.ops.render.render(write_still=True)
