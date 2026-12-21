"""Textured headless EEVEE stills of the harbour tile (evidence only; approval happens in engine):
beach_base with the harbour works and the store (house_cottage_b) where data/tiles/harbor.ron places
them. lib/still.py binds the colour and tileable slots; it has no unique-map binding, so `unique_bind`
here binds the stone's baked albedo, ORM roughness and AO and normal on UV0 before it runs. The compare
view stands the approved lighthouse and its keeper's cottage on a second beach_base beside the
harbour (one tile along the coast, toward edge 5), under the one kit sun, at real-metre scale; the
stone view stands the approved stone well on the apron beside the quay.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/harbor/still.py -- <out dir>
"""
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts/blender"))

import bpy  # noqa: E402
from mathutils import Vector  # noqa: E402

from lib import still  # noqa: E402

HEROES = [("harbor", (0.0, 0.0), 0.0, 0.0), ("house_cottage_b", (4.054, -7.821), 30.0, 0.3)]
# The neighbour along the coast across edge 5: two apothems along the edge's outward normal (runtime
# (x, z) of edge 5's normal is (cos 300, sin 300)).
NB = (2 * 13.856406 * math.cos(math.radians(300)), 2 * 13.856406 * math.sin(math.radians(300)))
LIGHTHOUSE = [("lighthouse", (-9.25, -1.0), 300.0, 0.0), ("house_cottage_b", (-6.0, -6.629), 120.0, 0.0)]
VIEWS = {
    "tile": ((30.0, -26.0, 24.0), (0.0, 0.0, 0.0)),
    "sea": ((24.0, -12.0, 7.0), (2.0, -1.0, -0.5)),
    "quay": ((9.5, -2.0, 2.2), (4.5, 3.0, -0.3)),
    "breakwater": ((11.0, -12.5, 2.4), (5.5, -6.5, -0.2)),
    "slipway": ((2.5, -15.5, 2.0), (-3.0, -9.0, -0.6)),
    "land": ((-16.0, 4.0, 6.0), (3.0, -3.0, 0.0)),
    "compare": ((40.0, -6.0, 18.0), (6.0, 14.0, 4.0)),
    "stone": ((0.013, -10.977, 2.6), (1.171, -4.371, 0.9)),
}
# The approved stone well on the apron (runtime (x, z), y = the apron top) for the stone-on-stone view.
WELL = ("well_stone", (0.165, 4.714), 0.0, 0.3)


_bind = still.bind


def unique_bind(mat, slot, sets, masks_png):
    """A `unique` slot: the piece's baked albedo x ORM AO on UV0, ORM G as roughness, the normal map."""
    if not slot.get("unique"):
        return _bind(mat, slot, sets, masks_png)
    piece = next(p for p in PIECES.values() if slot is p["slots"].get(mat.name.split(".")[0]))
    mat.use_backface_culling = True
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    uvn = nt.nodes.new("ShaderNodeUVMap")
    uvn.uv_map = "UVMap"

    def tex(ch, non_color):
        n = nt.nodes.new("ShaderNodeTexImage")
        n.image = still.image(still.KIT / f"{piece['maps'][ch]}.png", non_color)
        nt.links.new(uvn.outputs["UV"], n.inputs["Vector"])
        return n

    alb, orm, nrm = tex("albedo", False), tex("orm", True), tex("normal", True)
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    occl, ins = still._mix(nt, "MULTIPLY")
    nt.links.new(alb.outputs["Color"], ins["A_Color"])
    nt.links.new(sep.outputs["Red"], ins["B_Color"])
    nt.links.new(next(x for x in occl.outputs if x.identifier == "Result_Color"), bsdf.inputs["Base Color"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nm.uv_map = "UVMap"
    nt.links.new(nrm.outputs["Color"], nm.inputs["Color"])
    nt.links.new(nm.outputs["Normal"], bsdf.inputs["Normal"])


still.bind = unique_bind
PIECES = {}


def turn(root, at, yaw_deg, y=0.0):
    root.rotation_mode = "XYZ"
    root.rotation_euler = (0.0, 0.0, -math.radians(yaw_deg))
    root.location = Vector((at[0], -at[1], y))
    bpy.context.view_layer.update()


def place(piece_id, pieces, sets, at, yaw_deg, y=0.0):
    lod0 = still.place(piece_id, pieces, sets)
    turn(lod0.parent, at, yaw_deg, y)
    return lod0


def shoot(scn, cam, out, view):
    loc, target = VIEWS[view]
    cam.location = Vector(loc)
    cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    scn.render.filepath = str(out / f"eevee-{view}.png")
    bpy.ops.render.render(write_still=True)


def main(out_dir):
    out = pathlib.Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    pieces, sets = still.load()
    PIECES.update(pieces)
    scn, cam = still.scene_setup()
    bpy.data.objects.remove(bpy.data.objects["Plane"], do_unlink=True)
    place("beach_base", pieces, sets, (0.0, 0.0), 0.0)
    for pid, at, yaw, y in HEROES:
        place(pid, pieces, sets, at, yaw, y)
    for view in ("tile", "sea", "quay", "breakwater", "slipway", "land"):
        shoot(scn, cam, out, view)
    well = place(WELL[0], pieces, sets, WELL[1], WELL[2], WELL[3])
    shoot(scn, cam, out, "stone")
    well.hide_render = True
    place("beach_base", pieces, sets, NB, 0.0)
    for pid, at, yaw, y in LIGHTHOUSE:
        place(pid, pieces, sets, (at[0] + NB[0], at[1] + NB[1]), yaw, y)
    shoot(scn, cam, out, "compare")


main(sys.argv[sys.argv.index("--") + 1])
