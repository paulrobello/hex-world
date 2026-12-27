"""Textured EEVEE stills of the town street pieces (docs/checkpoints/town_street). Paving samples its set on UV0 times
`tileUvScale`, which lib/still.py does not do; every other slot binds as lib/still.py does.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town_street/render.py -- <out dir> [--stage] [view ...]

--stage reads the town pieces and the paving set from target/kit-stage instead of assets/kit. `--lod N` draws
that LOD of the town pieces."""
import json
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts/blender"))
import bpy
from mathutils import Matrix, Vector

from lib import hexgeo, still

args = sys.argv[sys.argv.index("--") + 1:]
STAGE = "--stage" in args
LOD = int(args[args.index("--lod") + 1]) if "--lod" in args else 0
if "--lod" in args:
    del args[args.index("--lod"):args.index("--lod") + 2]
args = [a for a in args if a != "--stage"]
OUT = pathlib.Path(args[0])
STAGED = ROOT / "target/kit-stage"
TOWN = {p["id"]: p for p in json.loads((pathlib.Path(__file__).parent / "handback/manifest-pieces.json").read_text())}
PIECES, SETS = still.load()
PIECES = PIECES | TOWN
SETS = SETS | json.loads((pathlib.Path(__file__).parent / "handback/manifest-materials.json").read_text())
A = hexgeo.APOTHEM


def set_map(name, ch):
    return (STAGED / f"materials/{name}/{name}.{ch}.png") if STAGE and name == "paving" else still.KIT / f"{SETS[name]['maps'][ch]}.png"


def masks(pid):
    p = STAGED / pid / f"{pid}.masks.png" if STAGE and pid in TOWN else still.KIT / f"{PIECES[pid]['maps']['masks']}.png"
    return p if p.exists() else None


def bind_uv(mat, slot, masks_png):
    mat.use_backface_culling = True
    nt = mat.node_tree
    n, link = nt.nodes, nt.links.new
    bsdf = next(x for x in n if x.type == "BSDF_PRINCIPLED")
    uvm = n.new("ShaderNodeUVMap")
    uvm.uv_map = "UVMap"
    mp = n.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (slot["tileUvScale"],) * 3
    link(uvm.outputs["UV"], mp.inputs["Vector"])
    tex = {}
    for ch in ("albedo", "orm", "normal"):
        t = tex[ch] = n.new("ShaderNodeTexImage")
        t.image = still.image(set_map(slot["tileable"], ch), ch != "albedo")
        link(mp.outputs["Vector"], t.inputs["Vector"])
    mix, ins = still._mix(nt, "MULTIPLY")
    link(tex["albedo"].outputs["Color"], ins["A_Color"])
    ins["B_Color"].default_value = (*slot.get("color", (1, 1, 1)), 1)
    col = next(x for x in mix.outputs if x.identifier == "Result_Color")
    if masks_png:
        mk = n.new("ShaderNodeTexImage")
        mk.image = still.image(masks_png, True)
        link(uvm.outputs["UV"], mk.inputs["Vector"])
        m2, ins = still._mix(nt, "MULTIPLY")
        link(col, ins["A_Color"])
        link(mk.outputs["Alpha"], ins["B_Color"])
        col = next(x for x in m2.outputs if x.identifier == "Result_Color")
    link(col, bsdf.inputs["Base Color"])
    sep = n.new("ShaderNodeSeparateColor")
    link(tex["orm"].outputs["Color"], sep.inputs["Color"])
    link(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nm = n.new("ShaderNodeNormalMap")
    nm.uv_map = "UVMap"
    link(tex["normal"].outputs["Color"], nm.inputs["Color"])
    link(nm.outputs["Normal"], bsdf.inputs["Normal"])


CACHE = {}


def piece(pid, rot=0, at=(0.0, 0.0, 0.0), offset=(0.0, 0.0, 0.0)):
    """`pid` turned by `rot` edge steps about its tile's centre `at`, `offset` in the tile's own frame."""
    if pid not in CACHE:
        glb = STAGED / pid / f"{pid}.glb" if STAGE and pid in TOWN else still.KIT / PIECES[pid]["glb"]
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(glb))
        bpy.context.view_layer.update()
        keep = bpy.data.objects[f"{pid}_lod{LOD if pid in TOWN or 'road' in pid else 0}"]
        keep.data.transform(keep.matrix_world)
        me = keep.data
        for o in [o for o in bpy.data.objects if o not in before]:
            bpy.data.objects.remove(o, do_unlink=True)
        for m in me.materials:
            slot = PIECES[pid]["slots"][m.name.split(".")[0]]
            if "tileUvScale" in slot:
                bind_uv(m, slot, masks(pid))
            else:
                still.bind(m, slot, SETS, masks(pid))
                # World-space sets: sample on world position, so neighbours line up as at runtime.
                for nd in list(m.node_tree.nodes):
                    if nd.type == "TEX_COORD":
                        g = m.node_tree.nodes.new("ShaderNodeNewGeometry")
                        for l in list(nd.outputs["Object"].links):
                            m.node_tree.links.new(g.outputs["Position"], l.to_socket)
        CACHE[pid] = me
    o = bpy.data.objects.new(pid, CACHE[pid])
    o.matrix_world = Matrix.Translation(at) @ Matrix.Rotation(math.radians(-60 * rot), 4, "Z") @ Matrix.Translation(offset)
    bpy.context.scene.collection.objects.link(o)
    return o


def lamps(rot, at):
    for sx in (1, -1):
        for sy in (1, -1):
            piece("town_lamp", rot, at, (sx * 6.4, sy * 3.62, 0.20))


def town(rot=0, at=(0, 0, 0), joined=(), lamp=True):
    """A town tile; `joined` are its own edges (0, 3) with another town street across them."""
    piece("meadow_base", rot, at)
    piece("town_street_center", rot, at)
    for e in (0, 3):
        piece("road_straight_edge", rot + e, at)
        if e in joined:
            piece("town_town_edge", rot + e, at)
    if lamp:
        lamps(rot, at)


def road(rot=0, at=(0, 0, 0)):
    piece("meadow_base", rot, at)
    piece("road_straight_center", rot, at)
    for e in (0, 3):
        piece("road_straight_edge", rot + e, at)


E1 = (2 * A, 0.0, 0.0)
one = lambda: town()  # noqa: E731
pair = lambda: (town(0, (0, 0, 0), (0,)), town(0, E1, (3,)))  # noqa: E731
turned = lambda: (town(0, (0, 0, 0), (0,)), town(3, E1, (0,)))  # noqa: E731
country = lambda: (town(), road(0, E1))  # noqa: E731
slant = lambda: (town(1, (0, 0, 0), (0,)), town(1, (A, -A * math.sqrt(3), 0), (3,)))  # noqa: E731
D = E1
# view: (scene, camera, look at, lens)
VIEWS = {
    "one": (one, (17, -24, 22), (0, 0, 0), 38),
    "one-top": (one, (0, -0.01, 48), (0, 0, 0), 50),
    "pair": (pair, (A + 14, -26, 24), (A, 0, 0), 38),
    "pair-top": (pair, (A, -0.01, 22), (A, 0, 0), 30),
    "pair-eye": (pair, (A - 5.5, -4.6, 1.9), (A + 2.5, -4.0, 0.2), 28),
    "pair-turned-top": (turned, (A, -0.01, 22), (A, 0, 0), 30),
    "country": (country, (A + 12, -22, 20), (A, 0, 0), 38),
    "country-top": (country, (A, -0.01, 18), (A, 0, 0), 30),
    "country-eye": (country, (A + 4.5, -5.6, 1.7), (A - 2.5, -3.6, 0.2), 28),
    "slant-top": (slant, (A / 2, -A * math.sqrt(3) / 2 - 0.01, 40), (A / 2, -A * math.sqrt(3) / 2, 0), 40),
    "ref3": (one, (3.4, -1.0, 1.6), (6.8, -4.6, 0.2), 35),
    "lamp": (one, (2.0, -0.6, 1.9), (6.4, -3.62, 1.9), 30),
    "lantern": (one, (5.3, -2.3, 2.9), (6.4, -3.62, 2.95), 50),
}
OUT.mkdir(parents=True, exist_ok=True)
for name in args[1:] or VIEWS:
    build, loc, look, lens = VIEWS[name]
    CACHE.clear()
    scn, cam = still.scene_setup()
    bpy.data.objects.remove(next(o for o in bpy.data.objects if o.type == "MESH"), do_unlink=True)
    scn.eevee.taa_render_samples = 24
    # Blender 5 worlds light through their node tree; `world.color` is the viewport's.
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
