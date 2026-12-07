"""Textured headless EEVEE stills of the lighthouse tile (evidence only; approval happens in engine):
beach_base with the lighthouse and the keeper's cottage (house_cottage_b) where
data/tiles/lighthouse.ron places them, the lamp head (the lamp part, LOD0) included. lib/still.py binds
the slots; this script adds the lamp, the hero yaws and the tile frame, plus a dusk view with the
night hook on (masks B x night x 4 added as emission, as kit_material.wesl does).

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/lighthouse/still.py -- <out dir>
"""
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts/blender"))

import bpy  # noqa: E402
from mathutils import Vector  # noqa: E402

from lib import still  # noqa: E402

# data/tiles/lighthouse.ron heroes: runtime (x, z) and yaw (piece +x -> (cos, sin) in (x, z)).
HEROES = [("lighthouse", (-9.25, -1.0), 300.0), ("house_cottage_b", (-6.0, -6.629), 120.0)]
# Runtime yaw is Quat::from_rotation_y(-yaw); runtime z is Blender -y, so Blender turns by -yaw about Z.
VIEWS = {
    # name: (camera location, look-at), Blender frame (runtime (x, z) -> Blender (x, -z)).
    "tile": ((26.0, -30.0, 26.0), (-4.0, 3.0, 4.0)),
    "tower": ((2.0, -9.0, 9.0), (-8.0, 2.0, 7.0)),
    "lantern": ((-4.5, -2.5, 17.0), (-9.25, 1.0, 15.6)),
    "yard": ((-14.3, 6.3, 2.4), (-8.6, 2.6, 1.0)),
    "back": ((-24.0, 18.0, 14.0), (-7.0, 3.0, 5.0)),
}
NIGHT = 0.9


def place_hero(piece_id, pieces, sets, at, yaw_deg):
    lod0 = still.place(piece_id, pieces, sets)
    root = lod0.parent
    root.rotation_mode = "XYZ"
    root.rotation_euler = (0.0, 0.0, -math.radians(yaw_deg))
    root.location = Vector((at[0], -at[1], 0.0))
    bpy.context.view_layer.update()
    return lod0


def add_lamp(pieces, sets, at, yaw_deg):
    """The lamp head: its GLB's lamp_lod0 part node at its own transform under the hero root."""
    piece = pieces["lighthouse"]
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(still.KIT / piece["glb"]))
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        if o.type == "MESH" and o.name.split(".")[0] != "lighthouse_lamp_lod0":
            bpy.data.objects.remove(o, do_unlink=True)
    bpy.context.view_layer.update()
    root = next(o for o in bpy.data.objects if o not in before and o.parent is None)
    root.rotation_mode = "XYZ"
    root.rotation_euler = (0.0, 0.0, -math.radians(yaw_deg))
    root.location = Vector((at[0], -at[1], 0.0))
    lamp = next(o for o in bpy.data.objects if o.name.split(".")[0] == "lighthouse_lamp_lod0")
    masks = still.masks_of(piece)
    for s in lamp.material_slots:
        name = s.material.name.split(".")[0]
        if name in piece["slots"]:
            still.bind(s.material, piece["slots"][name], sets, masks)
    return lamp


def night_on(objs, pieces):
    """Emission = base colour x masks B x night x 4 on the emitting slots (the *_glass slots)."""
    for o in objs:
        for s in o.material_slots:
            name = s.material.name.split(".")[0]
            if not name.endswith("_glass"):
                continue
            piece = next(p for p in pieces.values() if name in p["slots"])
            col = piece["slots"][name].get("color", [1, 1, 1])
            bsdf = next(n for n in s.material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            bsdf.inputs["Emission Color"].default_value = (*col, 1.0)
            bsdf.inputs["Emission Strength"].default_value = NIGHT * 4.0


def main(out_dir):
    out = pathlib.Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    pieces, sets = still.load()
    scn, cam = still.scene_setup()
    bpy.data.objects.remove(bpy.data.objects["Plane"], do_unlink=True)
    objs = [still.place("beach_base", pieces, sets)]
    for pid, at, yaw in HEROES:
        objs.append(place_hero(pid, pieces, sets, at, yaw))
    objs.append(add_lamp(pieces, sets, HEROES[0][1], HEROES[0][2]))
    for view, (loc, target) in VIEWS.items():
        cam.location = Vector(loc)
        cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
        scn.render.filepath = str(out / f"eevee-{view}.png")
        bpy.ops.render.render(write_still=True)
    # Dusk: dim sun and sky, lens and windows lit.
    night_on(objs, pieces)
    sun = bpy.data.objects["sun"]
    sun.data.energy = 0.25
    scn.world.color = (0.03, 0.04, 0.08)
    for view in ("tile", "lantern"):
        loc, target = VIEWS[view]
        cam.location = Vector(loc)
        cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
        scn.render.filepath = str(out / f"eevee-{view}-dusk.png")
        bpy.ops.render.render(write_still=True)


main(sys.argv[sys.argv.index("--") + 1])
