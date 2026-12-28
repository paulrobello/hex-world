"""Textured EEVEE stills of the sharp town bend with its house, shops and lamps, a town street at edge 0 and a town
junction at edge 1. Piece loading and slot binding are docs/checkpoints/town_street/render.py's, up to its scenes.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-bend-60/render.py -- <out dir> [--stage] [--lod N] [view ...]

--stage reads the bend from target/kit-stage instead of assets/kit."""
# ruff: noqa: F821  (names of the shared renderer)
import json
import math
import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent
_src = HERE.parent / "town_street/render.py"
_code = _src.read_text().split("\nE1 = ")[0].replace("__file__", repr(str(_src)))
exec(compile(_code, str(_src), "exec"))  # noqa: S102

TOWN = {"town_bend_60_center": json.loads((HERE / "handback/manifest-piece.json").read_text())}
PIECES = PIECES | TOWN  # noqa: F821


def heroes(path):
    return [(m[1], *map(float, (m[2], m[3], m[4] or 0, m[5]))) for m in re.finditer(
        r'\(piece: "(\w+)", at: \(([-\d.]+), ([-\d.]+)\),(?: y: ([\d.]+),)? yaw_deg: ([\d.]+)\)', path.read_text())]


HERE_HEROES = heroes(HERE / "handback/town_bend_60.ron")
assert len(HERE_HEROES) == 8


def set_map(name, ch):
    return still.KIT / f"{SETS[name]['maps'][ch]}.png"  # noqa: F821


def props(rows, rot=0, at=(0, 0, 0)):
    for pid, x, z, y, yaw in rows:
        a = math.radians(60 * rot)
        p = (x * math.cos(a) - z * math.sin(a), x * math.sin(a) + z * math.cos(a))
        piece(pid, yaw / 60 + rot, (at[0] + p[0], at[1] - p[1], at[2] + y))


def bend(joined=(), built=True, paved=True):
    piece("meadow_base")
    piece("town_bend_60_center" if paved else "road_bend_60_center")
    for e in (0, 1):
        piece(f"road_bend_60_edge_e{e}", e)
        if e in joined:
            piece("town_town_edge", e)
    if built:
        props(HERE_HEROES)


def street(built=True):
    at = (2 * A, 0.0, 0.0)
    town(0, at, (3,), False)
    if built:
        props(heroes(ROOT / "data/tiles/town_street.ron"), 0, at)


def junction(built=True):
    # Turned so its arm 4 meets the bend's edge 1.
    at = (A, -A * math.sqrt(3), 0.0)
    piece("meadow_base", 0, at)
    piece("town_junction_center", 0, at)
    for e in (0, 2, 4):
        piece("road_straight_edge", e, at)
    piece("town_town_edge", 4, at)
    if built:
        props(heroes(ROOT / "data/tiles/town_junction.ron"), 0, at)


full = lambda: (bend((0, 1)), street(), junction())  # noqa: E731
bare = lambda: (bend((0, 1), False), street(False), junction(False))  # noqa: E731
one = lambda: bend()  # noqa: E731
S3 = math.sqrt(3)
VIEWS = {
    "tile": (one, (24, -24, 24), (0, 0.5, 0), 38),
    "tile-back": (one, (-22, 20, 20), (0, 0, 0), 36),
    "top": (one, (0, -0.01, 48), (0, 0, 0), 48),
    "paving-top": (lambda: bend(built=False), (0, -0.01, 48), (0, 0, 0), 48),
    "scene": (full, (40, -2, 36), (9, -9, 0), 34),
    "outer-top": (lambda: bend(built=False), (0.2, -0.1, 17), (0.2, -0.09, 0), 34),
    "front-top": (one, (0.5, -0.6, 20), (0.5, -0.59, 0), 34),
    "inner-top": (bare, (9.2, -5.3, 14), (9.2, -5.29, 0), 32),
    "inner-eye": (full, (12.6, -4.5, 1.8), (6.0, -3.6, 0.2), 24),
    "street-eye": (full, (9.8, -1.4, 1.8), (-1.2, 1.6, 1.5), 24),
    "pavement-eye": (one, (8.6, 4.6, 1.8), (0.2, 3.0, 0.8), 24),
    "forecourt": (one, (1.6, 0.6, 1.7), (-0.6, 5.0, 0.3), 24),
    "seam-street": (full, (A - 6, 4.6, 1.9), (A + 2.5, 4.0, 0.2), 28),
    "seam-street-top": (bare, (A, -0.01, 22), (A, 0, 0), 30),
    "seam-junction-top": (bare, (A / 2, -A * S3 / 2 - 0.01, 22), (A / 2, -A * S3 / 2, 0), 30),
    "seam-junction": (full, (A / 2 - 5.6, -A * S3 / 2 + 3.0, 1.9), (A / 2 + 0.2, -A * S3 / 2 - 4.6, 0.2), 28),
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
