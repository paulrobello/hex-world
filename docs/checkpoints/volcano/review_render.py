"""Textured headless EEVEE stills of the volcano at rest, for the owner review sheet (the mountain's
review_render.py with the volcano's views).

Run (from the repo root):
  "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/volcano/review_render.py -- \\
      <volcano stage dir> <out dir> [shots, comma separated: ref1,low,crater,tongue,top] [lod]

The stage dir is `make kit-build PIECE=volcano`'s output (GLB plus PNG maps). The unique rock and ash take
the piece albedo times ORM.R, the tangent normal and ORM.G roughness on UV0; the cap takes the grass set
in world space times masks.A, the skirt the soil set. The lava part stays hidden, as at rest. ref1 is
ref-1's view. Sun from the kit sun direction, a grey sky, AgX: evidence only, the look is judged in engine.
"""
import math
import pathlib
import sys

import bpy
from mathutils import Vector

args = sys.argv[sys.argv.index("--") + 1:]
STAGE, OUT = pathlib.Path(args[0]), pathlib.Path(args[1])
SHOTS = (args[2] if len(args) > 2 else "ref1,low,crater,tongue,top").split(",")
LOD = int(args[3]) if len(args) > 3 else 0
REPO = pathlib.Path(__file__).resolve().parents[3]
SETS = REPO / "assets/kit/p1/materials"
OUT.mkdir(parents=True, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
scn = bpy.context.scene


def load(path, non_color):
    img = bpy.data.images.load(str(path))
    img.colorspace_settings.name = "Non-Color" if non_color else "sRGB"
    return img


def import_glb(path, keep):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        if o.type == "MESH" and o.name != keep:
            o.hide_render = True
    return next(o for o in new if o.name == keep)


def node(nt, kind, **inputs):
    n = nt.nodes.new(kind)
    for k, v in inputs.items():
        n.inputs[k].default_value = v
    return n


def world_tex(nt, img, tile_m):
    """Box-projected world-space sample of a tileable set (the runtime's tile frame, roughly)."""
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (1.0 / tile_m,) * 3
    nt.links.new(geo.outputs["Position"], mp.inputs["Vector"])
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image, t.projection, t.projection_blend = img, "BOX", 0.25
    nt.links.new(mp.outputs["Vector"], t.inputs["Vector"])
    return t


def uv_tex(nt, img):
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = img
    uvn = nt.nodes.new("ShaderNodeUVMap")
    uvn.uv_map = "UVMap"
    nt.links.new(uvn.outputs["UV"], t.inputs["Vector"])
    return t


def mul(nt, a, b):
    m = nt.nodes.new("ShaderNodeMix")
    m.data_type, m.blend_type = "RGBA", "MULTIPLY"
    ins = {s.identifier: s for s in m.inputs}
    ins["Factor_Float"].default_value = 1.0
    for key, x in (("A_Color", a), ("B_Color", b)):
        if isinstance(x, tuple):
            ins[key].default_value = x
        else:
            nt.links.new(x, ins[key])
    return next(s for s in m.outputs if s.identifier == "Result_Color")


def tileable(mat, set_id, tile_m, masks_img, tint=(1.0, 1.0, 1.0), rough=0.9):
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    alb = world_tex(nt, load(SETS / set_id / f"{set_id}.albedo.png", False), tile_m)
    col = mul(nt, alb.outputs["Color"], (*tint, 1.0))
    if masks_img is not None:
        mk = uv_tex(nt, masks_img)
        col = mul(nt, col, mk.outputs["Alpha"])
    nt.links.new(col, bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Specular IOR Level"].default_value = 0.3


def unique(mat, stage, piece):
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    alb = uv_tex(nt, load(stage / f"{piece}.albedo.png", False))
    orm = uv_tex(nt, load(stage / f"{piece}.orm.png", True))
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(mul(nt, alb.outputs["Color"], sep.outputs["Red"]), bsdf.inputs["Base Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nm = uv_tex(nt, load(stage / f"{piece}.normal.png", True))
    nmap = nt.nodes.new("ShaderNodeNormalMap")
    nmap.uv_map = "UVMap"
    nt.links.new(nm.outputs["Color"], nmap.inputs["Color"])
    nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])
    bsdf.inputs["Specular IOR Level"].default_value = 0.3


piece = import_glb(STAGE / "volcano.glb", f"volcano_lod{LOD}")
masks = load(STAGE / "volcano.masks.png", True)
for slot in piece.material_slots:
    m = slot.material
    name = m.name.split(".")[0]
    if name.endswith("_cap"):
        tileable(m, "grass", 2.0, masks)
    elif name.endswith("_skirt"):
        tileable(m, "soil", 4.0, None, tint=(2.5, 2.5, 2.5), rough=0.95)
    else:
        unique(m, STAGE, "volcano")

# Light: the kit sun, runtime (200, 400, 150) -> Blender (200, -150, 400), and a grey sky.
sun_dir = Vector((200.0, -150.0, 400.0)).normalized()
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 4.0, math.radians(1.5)
sun.rotation_euler = (-sun_dir).to_track_quat("-Z", "Y").to_euler()
scn.collection.objects.link(sun)
scn.world = bpy.data.worlds.new("sky")
bg = scn.world.node_tree.nodes["Background"]
bg.inputs["Color"].default_value, bg.inputs["Strength"].default_value = (0.62, 0.66, 0.72, 1.0), 0.9
scn.render.engine = "BLENDER_EEVEE"
scn.eevee.taa_render_samples = 32
scn.view_settings.view_transform = "AgX"
scn.render.resolution_x, scn.render.resolution_y = 1600, 1000
scn.render.use_stamp_date = scn.render.use_stamp_render_time = False
scn.render.film_transparent = False


def shoot(name, elev_deg, azim_deg, dist, target, lens=50.0):
    cam = bpy.data.objects.new(name, bpy.data.cameras.new(name))
    cam.data.lens, cam.data.clip_end = lens, 2000.0
    e, a = math.radians(elev_deg), math.radians(azim_deg)
    t = Vector(target)
    cam.location = t + dist * Vector((math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e)))
    cam.rotation_euler = (t - cam.location).to_track_quat("-Z", "Y").to_euler()
    scn.collection.objects.link(cam)
    scn.camera = cam
    scn.render.filepath = str(OUT / f"{name}{'' if LOD == 0 else f'-lod{LOD}'}.png")
    bpy.ops.render.render(write_still=True)


def top_down(name, half=50.0):
    cam = bpy.data.objects.new(name, bpy.data.cameras.new(name))
    cam.data.type, cam.data.ortho_scale, cam.data.clip_end = "ORTHO", 2.0 * half, 500.0
    cam.location = (0.0, 0.0, 200.0)
    scn.collection.objects.link(cam)
    scn.camera = cam
    rx, ry = scn.render.resolution_x, scn.render.resolution_y
    scn.render.resolution_x = scn.render.resolution_y = 1000
    scn.render.filepath = str(OUT / f"{name}.png")
    bpy.ops.render.render(write_still=True)
    scn.render.resolution_x, scn.render.resolution_y = rx, ry


if "ref1" in SHOTS:
    shoot("ref1", 40.0, -60.0, 185.0, (0.0, 0.0, 4.0))
if "low" in SHOTS:
    shoot("low", 13.0, -90.0, 130.0, (0.0, 0.0, 11.0))
if "crater" in SHOTS:
    shoot("crater", 45.0, -60.0, 34.0, (0.0, 0.0, 25.0), lens=35.0)
if "tongue" in SHOTS:
    shoot("tongue", 28.0, -38.0, 26.0, (28.0, 0.0, 1.0), lens=35.0)
if "top" in SHOTS:
    top_down("top")
