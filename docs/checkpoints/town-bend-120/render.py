"""Textured EEVEE stills of the wide town bend with its buildings, lamps, edge pieces and base, a town street on edge 0
and a town junction on edge 2. Piece loading and slot binding are docs/checkpoints/town_street/render.py's, up to its
scenes; tiles are placed from their `.ron` files.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-bend-120/render.py -- <out dir> [--stage] [--lod N] [view ...]

--stage reads the bend from target/kit-stage instead of assets/kit."""
import json
import math
import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent
_src = HERE.parent / "town_street/render.py"
_code = _src.read_text().split("\nE1 = ")[0].replace("__file__", repr(str(_src)))
exec(compile(_code, str(_src), "exec"))  # noqa: S102

TOWN = {"town_bend_120_center": json.loads((HERE / "handback/manifest-piece.json").read_text())}
PIECES = PIECES | TOWN  # noqa: F821


def set_map(name, ch):
    return still.KIT / f"{SETS[name]['maps'][ch]}.png"  # noqa: F821


def on_walls(mat):
    """World-space sets as kit_common.wesl `tile_frame` lays them: along the wall, whatever way it faces.
    lib/still.py's box projection stretches them on a wall turned off the axes."""
    nt = mat.node_tree
    boxes = [n for n in nt.nodes if n.type == "TEX_IMAGE" and n.projection == "BOX"]
    if not boxes:
        return
    new, link = nt.nodes.new, nt.links.new

    def vec(op, a, b=None, value=None):
        n = new("ShaderNodeVectorMath")
        n.operation = op
        link(a, n.inputs[0])
        if b is not None:
            link(b, n.inputs[1])
        if value is not None:
            n.inputs[1].default_value = value
        return n.outputs["Value" if op == "DOT_PRODUCT" else "Vector"]
    geo = new("ShaderNodeNewGeometry")
    pos, normal = geo.outputs["Position"], geo.outputs["Normal"]
    side = vec("NORMALIZE", vec("CROSS_PRODUCT", normal, value=(0, 0, -1)))
    wall, xyz = new("ShaderNodeCombineXYZ"), new("ShaderNodeSeparateXYZ")
    link(vec("DOT_PRODUCT", pos, side), wall.inputs["X"])
    link(pos, xyz.inputs["Vector"])
    link(xyz.outputs["Z"], wall.inputs["Y"])
    nz, up, steep, mix = (new(f"ShaderNode{n}") for n in ("SeparateXYZ", "Math", "Math", "Mix"))
    link(normal, nz.inputs["Vector"])
    up.operation, steep.operation, steep.inputs[1].default_value = "ABSOLUTE", "LESS_THAN", 0.5
    link(nz.outputs["Z"], up.inputs[0])
    link(up.outputs[0], steep.inputs[0])
    mix.data_type = "VECTOR"
    link(steep.outputs[0], mix.inputs[0])
    ends = [i for i in mix.inputs if i.type == "VECTOR" and i.name in "AB"]
    link(pos, ends[0])
    link(wall.outputs["Vector"], ends[1])
    for n in boxes:
        n.projection = "FLAT"
        for l in n.inputs["Vector"].links:
            mapping = l.from_node
        link(next(o for o in mix.outputs if o.type == "VECTOR"), mapping.inputs["Vector"])


_piece = piece  # noqa: F821


def piece(pid, *place):
    fresh = pid not in CACHE  # noqa: F821
    o = _piece(pid, *place)
    for m in o.data.materials if fresh else ():
        on_walls(m)
    return o


def tile(path, rot=0, at=(0.0, 0.0), joined=(), built=True, looks=()):
    """The tile of a `.ron` file turned by `rot`, its centre at Blender `at`; `joined`: its own edges with a paved
    neighbour; `looks`: hero variants to draw in place of its buildings, in order."""
    text = (ROOT / path).read_text()  # noqa: F821
    o = (*at, 0.0)
    piece(re.search(r'base: "(\w+)"', text)[1], rot, o)
    piece(re.search(r'center: Some\("(\w+)"\)', text)[1], rot, o)  # noqa: F821
    kinds = re.findall(r"\(kind: (\w+)", text[text.index("edges:"):text.index("center:")])
    for e in (e for e, k in enumerate(kinds) if k == "Road"):
        piece("road_straight_edge", rot + e, o)  # noqa: F821
        if e in joined:
            piece("town_town_edge", rot + e, o)  # noqa: F821
    heroes = re.findall(r'\(piece: "(\w+)", at: \(([-\d.]+), ([-\d.]+)\),(?: y: ([\d.]+),)? yaw_deg: ([\d.]+)\)', text)
    for i, (pid, x, z, y, yaw) in enumerate(heroes if built else []):
        a = math.radians(-60 * rot)
        x, y0 = float(x), -float(z)
        pid = looks[i] if i < len(looks) else pid
        piece(pid, float(yaw) / 60 + rot,  # noqa: F821
              (at[0] + x * math.cos(a) - y0 * math.sin(a), at[1] + x * math.sin(a) + y0 * math.cos(a), float(y or 0)))


BEND = "docs/checkpoints/town-bend-120/handback/town_bend_120.ron"
LOOKS = ("town_shop_cream", "town_shop", "town_house", "town_shop_sage")
E0 = (2 * A, 0.0)  # noqa: F821
E2 = (-A, -A * math.sqrt(3))  # noqa: F821


def alone(built=True):
    tile(BEND, built=built, looks=LOOKS)


def full(built=True):
    tile(BEND, joined=(0, 2), built=built, looks=LOOKS)
    tile("data/tiles/town_street.ron", 0, E0, (3,), built)
    tile("data/tiles/town_junction.ron", 1, E2, (4,), built)


def bare():
    full(False)


VIEWS = {
    "tile": (alone, (9, -30, 27), (-0.5, 0, 0), 38),
    "tile-back": (alone, (-20, 24, 24), (0, 0, 0), 38),
    "scene": (full, (34, -40, 40), (4, -6, 0), 34),
    "top": (alone, (0, -0.001, 60), (0, 0, 0), None),
    "bare-top": (bare, (0, -0.01, 50), (0, 0, 0), 54),
    "outside-top": (bare, (-1.4, 4.4, 17), (-1.4, 4.41, 0), 34),
    "inside-top": (bare, (3.4, -5.9, 13), (3.4, -5.89, 0), 34),
    "outside-eye": (full, (7.5, 1.2, 1.9), (-2.5, 6.0, 1.3), 24),
    "outside-low": (full, (0.6, 2.2, 1.7), (-3.6, 5.6, 0.3), 24),
    "outside-walk": (full, (9.6, 4.5, 1.8), (-0.5, 4.6, 1.0), 26),
    "inside-eye": (full, (-1.2, 1.6, 1.8), (4.4, -7.0, 0.9), 26),
    "gap": (full, (-0.2, 3.2, 1.7), (1.7, 7.6, 0.6), 26),
    "seam-street": (full, (A - 6, 4.6, 1.9), (A + 2.5, 4.0, 0.2), 28),  # noqa: F821
    "seam-street-top": (bare, (A, -0.01, 22), (A, 0, 0), 30),  # noqa: F821
    "seam-junction-top": (bare, (-A / 2, -12.01, 22), (-A / 2, -12, 0), 30),  # noqa: F821
    "seam-junction": (full, (-0.6, -7.6, 1.9), (-5.2, -15.0, 0.2), 28),
}
OUT.mkdir(parents=True, exist_ok=True)  # noqa: F821
for name in args[1:] or VIEWS:  # noqa: F821
    build, loc, look, lens = VIEWS[name]
    CACHE.clear()  # noqa: F821
    scn, cam = still.scene_setup()  # noqa: F821
    bpy.data.objects.remove(next(o for o in bpy.data.objects if o.type == "MESH"), do_unlink=True)  # noqa: F821
    scn.eevee.taa_render_samples = 24
    next(n for n in scn.world.node_tree.nodes if n.type == "BACKGROUND").inputs["Color"].default_value = (0.42, 0.50, 0.62, 1)
    if lens is None:  # a plan: perspective would lean the roofs over the border
        cam.data.type, cam.data.ortho_scale = "ORTHO", 54.0
    else:
        cam.data.lens = lens
    build()
    loc, look = Vector(loc), Vector(look)  # noqa: F821
    cam.location = loc
    cam.rotation_euler = (look - loc).to_track_quat("-Z", "Y").to_euler()
    scn.render.image_settings.file_format = "JPEG"
    scn.render.image_settings.quality = 88
    scn.render.filepath = str(OUT / f"{name}.jpg")  # noqa: F821
    bpy.ops.render.render(write_still=True)  # noqa: F821
