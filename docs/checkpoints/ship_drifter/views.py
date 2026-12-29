"""Textured EEVEE pictures of `ship_drifter` (evidence only: not Bevy's tonemapper): the four views from the
wheel's eye, the reference's angle, and any LOD. Back faces are culled, as the game culls them.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/ship_drifter/views.py -- <stage dir> <out dir> [view ...]
"""
import importlib.util
import json
import math
import pathlib
import sys

import bpy
from mathutils import Vector

ROOT = pathlib.Path(__file__).resolve().parents[3]
P = "ship_drifter"
COLOURS = {"hull": ((0.02, 0.021, 0.024), 0.45), "red": ((0.25, 0.045, 0.036), 0.7), "white": ((0.68, 0.67, 0.62), 0.5),
           "buff": ((0.56, 0.4, 0.19), 0.45), "iron": ((0.03, 0.03, 0.033), 0.5), "sail": ((0.36, 0.1, 0.055), 0.85),
           "lamp_glass": ((0.36, 0.30, 0.20), 0.2)}
EYE = (-0.85, 0.0, 2.95)
# name: (camera, look at, vertical fov, size, lod, water)
W = (1280, 800)
VIEWS = {
    "wheel-ahead": (EYE, (1, 0, -0.07), 60, W, 0, True),
    "wheel-down": (EYE, (0.866, 0, -0.5), 60, W, 0, True),
    "wheel-port": (EYE, (0, 1, -0.12), 60, W, 0, True),
    "wheel-starboard": (EYE, (0, -1, -0.12), 60, W, 0, True),
    "wheel-aft": (EYE, (-1, 0, -0.1), 60, W, 0, True),
    "wheel-lamp": (EYE, (-0.62, 0.62, 0.12), 60, W, 0, True),
    "hero": ((17.6, 11.6, 7.8), (0.4, 0.0, 3.2), 34, (1600, 1200), 0, False),
    "stern": ((-16.5, -12, 5.0), (-0.4, 0.0, 3.2), 34, (1600, 1200), 0, False),
    "side": ((0, 40, 3.2), (0, 0, 3.8), 17, (1600, 1000), 0, False),
    "top": ((0.01, 0, 45), (0, 0, 0), 14, (1600, 700), 0, False),
    "deck": ((-0.2, 3.6, 3.6), (3.6, -0.4, 1.0), 50, W, 0, True),
    "quarter-low": ((-13.5, 6.5, 0.4), (-6.0, 0.0, 0.2), 34, W, 0, False),
    "bow-low": ((13.0, 5.5, 0.2), (6.0, 0.0, 0.6), 34, W, 0, False),
    "house": ((3.2, 4.6, 3.6), (-1.2, 0.0, 2.3), 42, W, 0, True),
    "aft-deck": ((-7.6, 0.9, 4.2), (-3.0, -0.2, 1.4), 55, W, 0, True),
    "lod1": ((17.6, 11.6, 7.8), (0.4, 0.0, 3.2), 34, (1200, 900), 1, False),
    "lod2": ((17.6, 11.6, 7.8), (0.4, 0.0, 3.2), 34, (1200, 900), 2, False),
}


def image(path, non_color):
    im = bpy.data.images.load(str(path))
    im.colorspace_settings.name = "Non-Color" if non_color else "sRGB"
    return im


def bind(mat, stage):
    mat.use_backface_culling = True
    mat.use_backface_culling_shadow = False
    slot = mat.name.split(".")[0][len(P) + 1:]
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")

    def tex(ch, nc):
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = image(stage / f"{P}.{ch}.png", nc)
        return t
    if slot == "planks":
        nt.links.new(tex("albedo", False).outputs["Color"], bsdf.inputs["Base Color"])
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(tex("orm", True).outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nt.links.new(tex("normal", True).outputs["Color"], nm.inputs["Color"])
        nt.links.new(nm.outputs["Normal"], bsdf.inputs["Normal"])
        return
    col, rough = COLOURS[slot]
    bsdf.inputs["Roughness"].default_value = rough
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    ins = {x.identifier: x for x in mix.inputs}
    ins["Factor_Float"].default_value = 1.0
    ins["A_Color"].default_value = (*col, 1)
    nt.links.new(tex("masks", True).outputs["Alpha"], ins["B_Color"])
    nt.links.new(next(x for x in mix.outputs if x.identifier == "Result_Color"), bsdf.inputs["Base Color"])


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    stage, out = pathlib.Path(args[0]).resolve(), pathlib.Path(args[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    names = args[2:] or list(VIEWS)
    spec = importlib.util.spec_from_file_location("still", ROOT / "scripts/blender/lib/still.py")
    still = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(still)
    scn, cam = still.scene_setup()
    ground = next(o for o in scn.objects if o.type == "MESH")
    gm = ground.data.materials[0]
    gb = next(n for n in gm.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bpy.ops.import_scene.gltf(filepath=str(stage / f"{P}.glb"))
    for m in list(bpy.data.materials):
        if m.name.startswith(P):
            bind(m, stage)
    ships = [o for o in scn.objects if o.type == "MESH" and o is not ground]
    scn.world.use_nodes = True
    bg = next(n for n in scn.world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (0.45, 0.55, 0.7, 1)
    bg.inputs["Strength"].default_value = 0.8
    cam.data.sensor_fit = "VERTICAL"
    cam.data.clip_start = 0.03
    scn.eevee.taa_render_samples = 32
    for n in names:
        at, look, fov, size, lod, water = VIEWS[n]
        for o in ships:
            o.hide_render = not o.name.endswith(f"_lod{lod}")
        ground.location.z = 0.0 if water else -1.56
        gb.inputs["Base Color"].default_value = (0.02, 0.09, 0.11, 1) if water else (0.32, 0.31, 0.30, 1)
        gb.inputs["Roughness"].default_value = 0.25 if water else 0.9
        d = Vector(look) if n.startswith("wheel") else Vector(look) - Vector(at)
        cam.location = at
        cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
        cam.data.angle = math.radians(fov)
        scn.render.resolution_x, scn.render.resolution_y = size
        scn.render.image_settings.file_format = "JPEG"
        scn.render.image_settings.quality = 88
        scn.render.filepath = str(out / f"{n}.jpg")
        bpy.ops.render.render(write_still=True)
    print(json.dumps({"views": names}))


main()
