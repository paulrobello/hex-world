"""Textured EEVEE stills of the town crossing with the street's buildings, lamps, edge pieces and base, two plain posts
where the beacons go, and a town street on edge 0. Piece loading and slot binding are
docs/checkpoints/town-bend-120/render.py's, up to its scenes; the paint's own albedo is bound here.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-crossing/render.py -- <out dir> [--stage] [--lod N] [view ...]

--stage reads the crossing from target/kit-stage instead of assets/kit."""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
_src = HERE.parent / "town-bend-120/render.py"
_code = _src.read_text().split("\nBEND = ")[0].replace("__file__", repr(str(_src)), 1)
exec(compile(_code, str(_src), "exec"))  # noqa: S102

ID = "town_crossing_center"
HERE = pathlib.Path(__file__).resolve().parent  # the code above has a HERE of its own
TOWN = {ID: json.loads((HERE / "handback/manifest-piece.json").read_text())}
PIECES = PIECES | TOWN  # noqa: F821
STREET = "data/tiles/town_street.ron"
_bent = piece  # noqa: F821


def piece(pid, *place):
    fresh = pid not in CACHE  # noqa: F821
    o = _bent(pid, *place)
    if fresh and pid == ID:
        mat = next(m for m in o.data.materials if m.name.startswith("road_paint"))
        slot = PIECES[ID]["slots"]["road_paint"]
        nt = mat.node_tree
        nt.nodes.clear()
        bsdf, end = nt.nodes.new("ShaderNodeBsdfPrincipled"), nt.nodes.new("ShaderNodeOutputMaterial")
        nt.links.new(bsdf.outputs[0], end.inputs[0])
        tex = nt.nodes.new("ShaderNodeTexImage")
        png = STAGED / ID / f"{ID}.albedo.png" if STAGE else still.KIT / f"{PIECES[ID]['maps']['albedo']}.png"  # noqa: F821
        tex.image = still.image(png, False)  # noqa: F821
        mix, ins = still._mix(nt, "MULTIPLY")  # noqa: F821
        nt.links.new(tex.outputs["Color"], ins["A_Color"])
        ins["B_Color"].default_value = (*slot["color"], 1)
        nt.links.new(next(x for x in mix.outputs if x.identifier == "Result_Color"), bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = slot["roughness"]
    return o


def post(x, y):
    bpy.ops.mesh.primitive_cylinder_add(radius=0.05, depth=2.3, location=(x, y, 0.2 + 1.15))  # noqa: F821
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.15, location=(x, y, 0.2 + 2.45))  # noqa: F821


def alone(built=True):
    text = (ROOT / STREET).read_text().replace("town_street_center", ID)  # noqa: F821
    tmp = OUT / "town_crossing.ron.tmp"  # noqa: F821
    tmp.write_text(text)
    tile(tmp, built=built)  # noqa: F821
    tmp.unlink()
    if built:
        for s in (1, -1):  # runtime (-2.65, 3.62) and (2.65, -3.62)
            post(-2.65 * s, -3.62 * s)


def full(built=True):
    alone(built)
    piece("town_town_edge", 0, (0.0, 0.0, 0.0))
    tile(STREET, 0, (2 * A, 0.0), (3,), built)  # noqa: F821


def bare():
    full(False)


def street():
    tile(STREET)  # noqa: F821


def street_pair():
    tile(STREET, joined=(0,))  # noqa: F821
    tile(STREET, 0, (2 * A, 0.0), (3,))  # noqa: F821


VIEWS = {
    "scene": (full, (-19, -5.5, 15), (1.0, 0.3, 0), 32),
    "scene-street": (street_pair, (-19, -5.5, 15), (1.0, 0.3, 0), 32),
    "ref1": (alone, (8.6, -4.9, 8.6), (-0.6, 0.3, 0), 30),
    "top": (alone, (0, -0.001, 60), (0, 0, 0), None),
    "bare-top": (bare, (0, -0.01, 21), (0, 0, 0), 40),
    "ref2": (bare, (-3.3, -5.6, 1.9), (0.3, -1.3, 0.05), 28),
    "kerb": (bare, (-3.6, -5.5, 1.5), (-1.4, -3.3, 0.1), 40),
    "kerb-road": (bare, (0.3, -0.6, 1.5), (2.0, -3.4, 0.1), 32),
    "kerb-flare": (bare, (3.2, -4.9, 1.0), (2.1, -3.45, 0.12), 45),
    "bars": (bare, (-2.6, -1.6, 1.7), (0.2, 0.4, 0.1), 35),
    "bars-near": (bare, (-1.4, -2.4, 1.2), (-0.7, -1.4, 0.1), 40),
    "walk": (full, (0.75, -4.9, 1.9), (0.2, 2.0, 0.4), 22),
    "drive": (full, (-9.0, -1.5, 1.7), (3.0, 0.0, 0.1), 32),
    "street-drive": (street, (-9.0, -1.5, 1.7), (3.0, 0.0, 0.1), 32),
    "seam": (bare, (9.0, -1.5, 1.9), (5.0, 1.0, 0.1), 30),
    "overview": (full, (40, -75, 70), (0, 0, 0), 60),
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
