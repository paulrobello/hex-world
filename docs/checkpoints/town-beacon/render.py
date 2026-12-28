"""Textured EEVEE stills of town_beacon (docs/checkpoints/town-beacon): the reference angles, and a scale shot beside
the street lamp and a 1.7 m person. By night the glass emits slot colour x masks B x 4, as kit_material.wesl does.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-beacon/render.py -- <out dir> [view ...]
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts/blender"))
import bpy
from mathutils import Vector

from lib import still

args = sys.argv[sys.argv.index("--") + 1:]
OUT = pathlib.Path(args[0])
PIECES, SETS = still.load()
BEACON = json.loads((pathlib.Path(__file__).parent / "handback/manifest-piece.json").read_text())
PIECES["town_beacon"] = BEACON
MIX_A = 6  # the Mix node's colour A socket
PAVING = (0.20, 0.19, 0.17, 1.0)


def bsdf_of(mat):
    return next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")


def put(pid, at, lod=0, night=False):
    piece = PIECES[pid]
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(still.KIT / piece["glb"]))
    bpy.context.view_layer.update()
    new = [o for o in bpy.data.objects if o not in before]
    keep = next(o for o in new if o.name.startswith(f"{pid}_lod{lod}"))
    keep.parent = None
    for o in new:
        if o is not keep:
            bpy.data.objects.remove(o, do_unlink=True)
    keep.location = Vector(at)
    masks = still.masks_of(piece)
    for s in keep.material_slots:
        slot = piece["slots"][s.material.name.split(".")[0]]
        nt = s.material.node_tree
        if pid.startswith("person"):
            t = nt.nodes.new("ShaderNodeTexImage")
            t.image = still.image(still.KIT / f"{piece['maps']['albedo']}.png", False)
            nt.links.new(t.outputs["Color"], bsdf_of(s.material).inputs["Base Color"])
            continue
        still.bind(s.material, slot | {"color": slot.get("color", (1, 1, 1))}, SETS, masks)
        b = bsdf_of(s.material)
        albedo = None
        if slot.get("unique"):
            uvn = nt.nodes.new("ShaderNodeUVMap")
            uvn.uv_map = "UVMap"
            albedo = nt.nodes.new("ShaderNodeTexImage")
            albedo.image = still.image(still.KIT / f"{piece['maps']['albedo']}.png", False)
            nt.links.new(uvn.outputs["UV"], albedo.inputs["Vector"])
            nt.links.new(albedo.outputs["Color"], next(n for n in nt.nodes if n.type == "MIX").inputs[MIX_A])
        if night:
            tex = next(n for n in nt.nodes if n.type == "TEX_IMAGE" and n is not albedo)
            sep = nt.nodes.new("ShaderNodeSeparateColor")
            nt.links.new(tex.outputs["Color"], sep.inputs["Color"])
            k = nt.nodes.new("ShaderNodeMath")
            k.operation = "MULTIPLY"
            k.inputs[1].default_value = 4.0
            nt.links.new(sep.outputs["Blue"], k.inputs[0])
            nt.links.new(k.outputs[0], b.inputs["Emission Strength"])
            if albedo:
                nt.links.new(albedo.outputs["Color"], b.inputs["Emission Color"])
            else:
                b.inputs["Emission Color"].default_value = (*slot["color"], 1)
    return keep


def row(night=False):
    put("town_lamp", (-1.3, 0, 0), night=night)
    put("town_beacon", (0, 0, 0), night=night)
    put("person_cap", (0.95, 0, 0))


one = lambda: put("town_beacon", (0, 0, 0))  # noqa: E731
lods = lambda: [put("town_beacon", (0.75 * (i - 1), 0, 0), lod=i) for i in range(3)]  # noqa: E731
# view: (scene, camera, look at, lens, size, night)
VIEWS = {
    "still-ref1": (one, (2.6, -5.2, 5.2), (0, 0, 1.28), 60, (500, 900), False),
    "still-ref3": (one, (0.0, -7.0, 1.4), (0, 0, 1.28), 60, (500, 900), False),
    "still-globe": (one, (0.5, -1.5, 2.6), (0, 0, 2.40), 75, (700, 700), False),
    "still-scale": (row, (0.4, -8.5, 1.7), (-0.2, 0, 1.68), 60, (1000, 1000), False),
    "still-scale-night": (lambda: row(True), (0.4, -8.5, 1.7), (-0.2, 0, 1.68), 60, (1000, 1000), True),
    "still-lods": (lods, (0.0, -8.0, 1.9), (0, 0, 1.28), 70, (900, 900), False),
}
OUT.mkdir(parents=True, exist_ok=True)
for name in args[1:] or VIEWS:
    build, loc, look, lens, size, night = VIEWS[name]
    scn, cam = still.scene_setup()
    scn.render.resolution_x, scn.render.resolution_y = size
    scn.eevee.taa_render_samples = 24
    bsdf_of(bpy.data.materials["ground"]).inputs["Base Color"].default_value = PAVING
    world = next(n for n in scn.world.node_tree.nodes if n.type == "BACKGROUND")
    world.inputs["Color"].default_value = (0.010, 0.012, 0.02, 1) if night else (0.42, 0.50, 0.62, 1)
    if night:
        bpy.data.objects["sun"].data.energy = 0.05
    build()
    cam.data.lens = lens
    cam.location = Vector(loc)
    cam.rotation_euler = (Vector(look) - cam.location).to_track_quat("-Z", "Y").to_euler()
    scn.render.image_settings.file_format = "JPEG"
    scn.render.image_settings.quality = 90
    scn.render.filepath = str(OUT / f"{name}.jpg")
    bpy.ops.render.render(write_still=True)
