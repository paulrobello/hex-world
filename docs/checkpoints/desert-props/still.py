"""Textured headless EEVEE stills of the desert props (evidence only: Blender's view transform is not
Bevy's): the whole family from ref-3's angle, or named pieces close up, each LOD0 (or --lod n) from
target/kit-stage with its maps bound as kit_material.wesl draws a unique slot.
Usage (repo root):
  Blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/desert-props/still.py -- <out.png>
      [--lod n] [--pieces a,b] [--yaw deg] [--back] [--dist factor]"""
import math
import pathlib
import sys

import bpy
from mathutils import Vector

ROOT = pathlib.Path(__file__).resolve().parents[3]
STAGE = ROOT / "target/kit-stage"
args = sys.argv[sys.argv.index("--") + 1:]


def opt(name, default):
    return args[args.index(name) + 1] if name in args else default


LOD, YAW, DIST = int(opt("--lod", 0)), float(opt("--yaw", 0)), float(opt("--dist", 1))
OWNER = {"cactus_column": "cactus_saguaro", "cactus_barrel": "cactus_saguaro", "cactus_prickly": "cactus_saguaro",
         "sandstone_small": "sandstone_large", "sandstone_small_b": "sandstone_large",
         "cactus_saguaro_b": "cactus_saguaro", "shrub_desert_b": "shrub_desert"}
# ref-3's two rows: (x, y, yaw degrees).
LAYOUT = {"cactus_saguaro": (-4.3, 1.9, -8), "cactus_column": (-1.1, 1.9, 0), "sandstone_large": (2.7, 1.9, 0),
          "cactus_barrel": (-3.6, -1.7, 0), "cactus_prickly": (-1.2, -1.7, 0), "shrub_desert": (1.2, -1.7, 0),
          "sandstone_small": (3.4, -1.7, 0)}
pieces = [p for p in opt("--pieces", ",".join(LAYOUT)).split(",") if (STAGE / p / f"{p}.glb").exists()]
family = "--pieces" not in args

bpy.ops.wm.read_factory_settings(use_empty=True)
scn = bpy.context.scene
scn.render.engine = "BLENDER_EEVEE"
scn.render.resolution_x, scn.render.resolution_y = 1600, 1195
scn.render.use_stamp_date = scn.render.use_stamp_render_time = False
scn.view_settings.view_transform = "AgX"
scn.view_settings.look = "AgX - Medium High Contrast"
world = scn.world = bpy.data.worlds.new("still")
world.color = (0.36, 0.37, 0.4)


def image(path, non_color):
    img = bpy.data.images.load(str(path), check_existing=True)
    img.colorspace_settings.name = "Non-Color" if non_color else "sRGB"
    return img


def bind(mat, piece, cards):
    src = STAGE / OWNER.get(piece, piece)
    nt, own = mat.node_tree, OWNER.get(piece, piece)
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    tex = {}
    for ch in ("albedo", "orm", "normal"):
        tex[ch] = nt.nodes.new("ShaderNodeTexImage")
        tex[ch].image = image(src / f"{own}.{ch}.png", ch != "albedo")
        tex[ch].extension = "EXTEND"
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex["orm"].outputs["Color"], sep.inputs["Color"])
    ao = nt.nodes.new("ShaderNodeMix")
    ao.data_type, ao.blend_type = "RGBA", "MULTIPLY"
    ins = {x.identifier: x for x in ao.inputs}
    ins["Factor_Float"].default_value = 0.6
    nt.links.new(tex["albedo"].outputs["Color"], ins["A_Color"])
    nt.links.new(sep.outputs["Red"], ins["B_Color"])
    nt.links.new(next(x for x in ao.outputs if x.identifier == "Result_Color"), bsdf.inputs["Base Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex["normal"].outputs["Color"], nm.inputs["Color"])
    nt.links.new(nm.outputs["Normal"], bsdf.inputs["Normal"])
    if cards:  # the engine shades a card's back with its front normal; Blender flips it, so flip it back
        geo = nt.nodes.new("ShaderNodeNewGeometry")
        sgn = nt.nodes.new("ShaderNodeMapRange")
        sgn.inputs["To Min"].default_value, sgn.inputs["To Max"].default_value = 1.0, -1.0
        nt.links.new(geo.outputs["Backfacing"], sgn.inputs["Value"])
        mul = nt.nodes.new("ShaderNodeVectorMath")
        mul.operation = "SCALE"
        nt.links.new(nm.outputs["Normal"], mul.inputs[0])
        nt.links.new(sgn.outputs["Result"], mul.inputs["Scale"])
        nt.links.new(mul.outputs[0], bsdf.inputs["Normal"])
        cut = nt.nodes.new("ShaderNodeMath")
        cut.operation = "GREATER_THAN"
        cut.inputs[1].default_value = 0.5
        nt.links.new(tex["albedo"].outputs["Alpha"], cut.inputs[0])
        nt.links.new(cut.outputs[0], bsdf.inputs["Alpha"])
    else:
        mat.use_backface_culling = True


size = Vector((0, 0, 0))
for i, p in enumerate(pieces):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(STAGE / p / f"{p}.glb"))
    new = [o for o in bpy.data.objects if o not in before]
    keep = next(o for o in new if o.type == "MESH" and o.name.startswith(f"{p}_lod{LOD}"))
    for o in new:
        if o is not keep and o.type == "MESH":
            bpy.data.objects.remove(o, do_unlink=True)
    x, y, yaw = LAYOUT.get(p, (0, 0, 0)) if family else (i * 2.2 - (len(pieces) - 1) * 1.1, 0, YAW)
    mw = keep.matrix_world.copy()
    keep.parent = None
    keep.matrix_world = mw
    keep.rotation_mode = "XYZ"
    keep.location = (x, y, 0)
    keep.rotation_euler[2] += math.radians(yaw)
    for s in keep.material_slots:
        bind(s.material, p, s.material.name.split(".")[0].endswith(("_spines", "_leaves")))
    size = Vector(max(a, b) for a, b in zip(size, keep.dimensions))

bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, 0))
gm = bpy.data.materials.new("ground")
gb = next(n for n in gm.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
gb.inputs["Base Color"].default_value = (0.33, 0.31, 0.30, 1) if family else (0.62, 0.45, 0.26, 1)
gb.inputs["Roughness"].default_value = 1.0
bpy.context.object.data.materials.append(gm)
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 4.2, math.radians(2)
to_sun = Vector((-0.62, -0.42, 0.75)) if "--back" not in args else Vector((0.55, 0.55, 0.7))
sun.rotation_euler = (-to_sun).to_track_quat("-Z", "Y").to_euler()
scn.collection.objects.link(sun)
cam = scn.camera = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
scn.collection.objects.link(cam)
if family:
    cam.data.lens = 60
    cam.location, look = Vector((-0.3, -17.6, 10.6)), Vector((-0.3, 0.7, 1.15))
else:
    cam.data.lens = 50
    span = max(size.z, size.x * 0.9, size.y * 0.9) + (len(pieces) - 1) * 1.6
    look = Vector((0, 0, size.z * 0.45))
    cam.location = look + Vector((-0.45, -1.0, 0.42)).normalized() * span * 2.1 * DIST
cam.rotation_euler = (look - cam.location).to_track_quat("-Z", "Y").to_euler()
scn.render.filepath = str(pathlib.Path(args[0]).resolve())
bpy.ops.render.render(write_still=True)
