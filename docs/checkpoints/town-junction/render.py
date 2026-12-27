"""Textured EEVEE stills of the town junction with three shops, its lamps and a town street joined to edge 0.
Piece loading and slot binding are docs/checkpoints/town_street/render.py's, up to its scenes.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-junction/render.py -- <out dir> [--stage] [--lod N] [view ...]

--stage reads the junction from target/kit-stage instead of assets/kit."""
import json
import math
import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent
_src = HERE.parent / "town_street/render.py"
_code = _src.read_text().split("\nE1 = ")[0].replace("__file__", repr(str(_src)))
exec(compile(_code, str(_src), "exec"))  # noqa: S102

TOWN = {"town_junction_center": json.loads((HERE / "handback/manifest-piece.json").read_text())}
PIECES = PIECES | TOWN  # noqa: F821
HEROES = [(m[1], *map(float, (m[2], m[3], m[4] or 0, m[5]))) for m in re.finditer(
    r'\(piece: "(\w+)", at: \(([-\d.]+), ([-\d.]+)\),(?: y: ([\d.]+),)? yaw_deg: ([\d.]+)\)',
    (HERE / "handback/town_junction.ron").read_text())]
assert len(HEROES) == 9


def set_map(name, ch):
    return still.KIT / f"{SETS[name]['maps'][ch]}.png"  # noqa: F821


def junction(at=(0, 0, 0), joined=(), built=True):
    piece("meadow_base", 0, at)
    piece("town_junction_center", 0, at)
    for e in (0, 2, 4):
        piece("road_straight_edge", e, at)
        if e in joined:
            piece("town_town_edge", e, at)
    if built:
        for pid, x, z, y, yaw in HEROES:
            piece(pid, yaw / 60, (at[0] + x, at[1] - z, at[2] + y))


def street(at, joined):
    town(0, at, joined)
    for x, y, rot, pid in ((-3.1, 5.65, 1.5, "town_house"), (3.8, 5.65, 1.5, "town_shop"),
                           (3.1, -5.65, 4.5, "town_house"), (-3.8, -5.65, 4.5, "town_shop")):
        piece(pid, rot, (at[0] + x, at[1] + y, 0))


NEXT = (2 * A, 0.0, 0.0)
full = lambda: (junction(joined=(0,)), street(NEXT, (3,)))  # noqa: E731
bare = lambda: (junction(joined=(0,), built=False), town(0, NEXT, (3,), False))  # noqa: E731
VIEWS = {
    "scene": (full, (26, -34, 32), (9, 0, 0), 36),
    "tile": (lambda: junction(joined=(0,)), (12, -28, 25), (0, 0, 0), 38),
    "top": (bare, (4, -0.01, 50), (4, 0, 0), 40),
    "corner-top": (bare, (3.4, 5.9, 13), (3.4, 5.91, 0), 34),
    "corner-shop-top": (full, (1.5, 2.6, 15), (3.6, 6.2, 0), 34),
    "corner-eye": (full, (-1.2, -1.6, 1.8), (4.4, 7.0, 0.9), 26),
    "corner-low": (full, (0.6, 3.2, 1.7), (4.2, 6.4, 0.2), 24),
    "corner-side": (full, (9.5, 4.4, 1.7), (3.2, 5.6, 0.3), 26),
    "seam": (full, (A - 6, 4.6, 1.9), (A + 2.5, 4.0, 0.2), 28),
    "seam-top": (bare, (A, -0.01, 22), (A, 0, 0), 30),
}
OUT.mkdir(parents=True, exist_ok=True)
for name in args[1:] or VIEWS:
    build, loc, look, lens = VIEWS[name]
    CACHE.clear()
    scn, cam = still.scene_setup()
    bpy.data.objects.remove(next(o for o in bpy.data.objects if o.type == "MESH"), do_unlink=True)
    scn.eevee.taa_render_samples = 24
    next(n for n in scn.world.node_tree.nodes if n.type == "BACKGROUND").inputs["Color"].default_value = (0.42, 0.50, 0.62, 1)
    cam.data.lens = lens
    build()
    loc, look = Vector(loc), Vector(look)
    cam.location = loc
    cam.rotation_euler = (look - loc).to_track_quat("-Z", "Y").to_euler()
    scn.render.image_settings.file_format = "JPEG"
    scn.render.image_settings.quality = 88
    scn.render.filepath = str(OUT / f"{name}.jpg")
    bpy.ops.render.render(write_still=True)
