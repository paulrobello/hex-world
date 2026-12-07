"""make lookdev-ibl-keyframes: generated skies -> assets/kit/p1/ibl/{dawn,dusk,night}.{specular,diffuse}.ktx2
(+ hashes to lookdev.json "iblKeyframes"). Day/night P5, plan Task 5.

Dawn and dusk are Cycles' Nishita sky with the sun on the runtime sun arc (`hooks::atmosphere`, through
KIT_SUN_DIR at noon), so their warm side faces where the key light comes from. Night is a procedural
moonlit gradient with no sun or moon (the sky layer draws those). Each sky is scaled so its diffuse map's
mean luminance equals the committed noon diffuse map's: the runtime scales every keyframe by the same
`Atmosphere.sky` intensity, so a swap at an hour midpoint keeps the image-based light level."""
import json
import math
import pathlib
import struct
import sys

import bpy
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from lib import bake, ibl, ktx2

OUT = pathlib.Path("assets/kit/p1/ibl")
STAGE = pathlib.Path("target/lookdev-ibl")
META = pathlib.Path("assets-source/lookdev/lookdev.json")
KIT_SUN_DIR = (0.553, 0.742, 0.379)  # crates/hex-render/src/lighting.rs
REC709 = np.array([0.2126, 0.7152, 0.0722])
WIDTH, HEIGHT, SAMPLES, SEED = 2048, 1024, 16, 0  # the noon HDRI is 2k; fixed seed for reproducibility

# Night gradient stops over sin(elevation) remapped to 0..1 (0 nadir, 0.5 horizon, 1 zenith), linear
# Rec.709. Only the shape matters: the whole sky is rescaled to the noon basis afterwards. The dome
# carries most of the energy so flat tile tops read from it.
NIGHT_STOPS = [
    (0.00, (0.020, 0.022, 0.030)),  # ground below: moonlit grass and soil
    (0.46, (0.035, 0.040, 0.052)),
    (0.50, (0.26, 0.30, 0.42)),     # faint pale glow at the horizon
    (0.60, (0.28, 0.38, 0.72)),
    (1.00, (0.32, 0.45, 1.00)),     # deep blue zenith, brightest so flat tile tops read
]

KEYFRAMES = {
    # hour: where the sky's sun sits on the runtime arc. sunIntensity scales the Nishita disc so it
    # tints the warm side without swamping the dome (a full disc at 6 degrees is ~75% of irradiance and
    # leaves flat tops at ~45% of noon once the mean is matched).
    "dawn": {"sky": "nishita", "hour": 6.5, "sunIntensity": 0.2},
    "dusk": {"sky": "nishita", "hour": 17.5, "sunIntensity": 0.2},
    "night": {"sky": "gradient", "stops": NIGHT_STOPS},
}


def sun_on_arc(hour):
    """`hex_render::hooks::atmosphere`'s sun arc (runtime frame, Y up): elevation, azimuth in radians."""
    x, y, z = KIT_SUN_DIR
    n = math.sqrt(x * x + y * y + z * z)
    x, y, z = x / n, y / n, z / n
    t = min(max((hour - 6.0) / 12.0, -0.25), 1.25)
    elev = math.asin(y) * math.sin(math.pi * t)
    az = math.atan2(z, x) + (t - 0.5) * 2.0
    return elev, az


def nishita_world(name, hour, sun_intensity):
    elev, az = sun_on_arc(hour)
    w = bpy.data.worlds.new(name)
    w.use_nodes = True
    nt = w.node_tree
    sky = nt.nodes.new("ShaderNodeTexSky")
    sky.sky_type = "MULTIPLE_SCATTERING"
    sky.sun_disc = True
    sky.sun_intensity = sun_intensity
    sky.sun_elevation = elev
    # Blender azimuth = -runtime azimuth (runtime = (x_b, z_b, -y_b)); Nishita's rotation is 90 deg - that.
    sky.sun_rotation = math.pi / 2 + az
    bg = next(n for n in nt.nodes if n.type == "BACKGROUND")
    nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
    sun = (math.cos(elev) * math.cos(az), math.sin(elev), math.cos(elev) * math.sin(az))
    return w, {"sunElevationDeg": round(math.degrees(elev), 3), "sunRotationDeg": round(math.degrees(sky.sun_rotation), 3),
               "sunDirRuntime": [round(c, 4) for c in sun], "skyType": "MULTIPLE_SCATTERING",
               "airDensity": sky.air_density, "aerosolDensity": sky.aerosol_density, "ozoneDensity": sky.ozone_density,
               "altitude": sky.altitude}


def gradient_world(name, stops):
    w = bpy.data.worlds.new(name)
    w.use_nodes = True
    nt = w.node_tree
    coord = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    remap = nt.nodes.new("ShaderNodeMath")
    remap.operation = "MULTIPLY_ADD"
    remap.inputs[1].default_value = 0.5
    remap.inputs[2].default_value = 0.5
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    els = ramp.color_ramp.elements
    while len(els) < len(stops):
        els.new(0.5)
    for el, (pos, rgb) in zip(els, stops):
        el.position = pos
        el.color = (*rgb, 1.0)
    ramp.color_ramp.interpolation = "EASE"
    bg = next(n for n in nt.nodes if n.type == "BACKGROUND")
    nt.links.new(coord.outputs["Generated"], sep.inputs[0])
    nt.links.new(sep.outputs["Z"], remap.inputs[0])
    nt.links.new(remap.outputs[0], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])
    return w, {"interpolation": "EASE", "stops": [[p, list(c)] for p, c in stops]}


def render_equirect(world, path):
    """Cycles equirect of the world alone, in Blender's own layout (the one `ibl.load_equirect` reads)."""
    s = bpy.context.scene
    for o in list(s.objects):
        bpy.data.objects.remove(o)
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.cycles.samples = SAMPLES
    s.cycles.seed = SEED
    s.cycles.use_animated_seed = False
    s.cycles.use_denoising = False
    s.world = world
    cam_data = bpy.data.cameras.new("pano")
    cam_data.type = "PANO"
    cam_data.panorama_type = "EQUIRECTANGULAR"
    cam = bpy.data.objects.new("pano", cam_data)
    s.collection.objects.link(cam)
    cam.rotation_euler = (math.pi / 2, 0, -math.pi / 2)  # looks down Blender +X: image centre = u 0.5
    s.camera = cam
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = WIDTH, HEIGHT, 100
    s.view_settings.view_transform = "Standard"
    s.view_settings.look = "None"
    s.view_settings.exposure = 0.0
    s.view_settings.gamma = 1.0
    s.render.image_settings.file_format = "OPEN_EXR"
    s.render.image_settings.color_depth = "32"
    s.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)
    eq = ibl.load_equirect(path)
    bpy.data.images.remove(next(i for i in bpy.data.images if i.filepath_raw.endswith(path.name)))
    return eq


def diffuse_level0(path):
    """Level 0 RGB of an RGBA16F cubemap written by `ktx2.write_cubemap_rgba16f`: (6, n, n, 3)."""
    b = pathlib.Path(path).read_bytes()
    n = struct.unpack_from("<I", b, 20)[0]
    off, size, _ = struct.unpack_from("<QQQ", b, 80)
    return np.frombuffer(b[off:off + size], np.float16).astype(np.float32).reshape(6, n, n, 4)[..., :3]


def stats(rgb):
    lum = rgb @ REC709
    return {"mean": float(lum.mean()), "faces": [float(lum[f].mean()) for f in range(6)],
            "rgb": [float(c) for c in rgb.reshape(-1, 3).mean(0)]}


noon = stats(diffuse_level0(OUT / "noon.diffuse.ktx2"))
STAGE.mkdir(parents=True, exist_ok=True)
OUT.mkdir(parents=True, exist_ok=True)
entries, counts = {}, {}
for name, spec in KEYFRAMES.items():
    if spec["sky"] == "nishita":
        world, params = nishita_world(name, spec["hour"], spec["sunIntensity"])
        params.update(hour=spec["hour"], sunIntensity=spec["sunIntensity"])
    else:
        world, params = gradient_world(name, spec["stops"])
    eq = render_equirect(world, STAGE / f"{name}.exr")
    raw = stats(ibl.irradiance(eq, size=32)[0][..., :3])
    scale = noon["mean"] / raw["mean"]
    eq = (eq * scale).astype(np.float32)
    diffuse = ibl.irradiance(eq, size=32)
    got = stats(diffuse[0][..., :3])
    counts[f"{name}.diffuse.ktx2"] = ktx2.write_cubemap_rgba16f(str(OUT / f"{name}.diffuse.ktx2"), diffuse)
    counts[f"{name}.specular.ktx2"] = ktx2.write_cubemap_rgba16f(str(OUT / f"{name}.specular.ktx2"),
                                                                ibl.prefilter(eq, base=256, samples=128))
    up = got["faces"][2] / noon["faces"][2]
    entries[name] = {**params, "sky": spec["sky"], "scale": round(scale, 6),
                     "diffuseMeanVsNoon": round(got["mean"] / noon["mean"], 4),
                     "diffuseUpVsNoon": round(up, 4),
                     "diffuseFacesVsNoon": [round(g / n, 4) for g, n in zip(got["faces"], noon["faces"])],
                     "diffuseMeanRgb": [round(c, 4) for c in got["rgb"]]}
    print(f"lookdev-ibl-keyframes: {name}: scale {scale:.5f}, diffuse mean {got['mean'] / noon['mean']:.4f} x noon, "
          f"+Y {up:.4f} x noon, faces {entries[name]['diffuseFacesVsNoon']}, rgb {entries[name]['diffuseMeanRgb']}")
for name, c in counts.items():
    print(f"lookdev-ibl-keyframes: {name}: {c['clamped']} channel values clamped to 65504, {c['nonFinite']} non-finite")

doc = json.loads(META.read_text())
doc["iblKeyframes"] = {
    "source": "generated in headless Blender by scripts/blender/lookdev_ibl_keyframes.py: dawn and dusk are "
              "Cycles Nishita (multiple scattering) skies with the sun on the runtime arc at the keyframe hour, "
              "night a procedural moonlit gradient (no sun, no moon); each rendered as a Cycles equirect, then "
              "scaled so the diffuse map's mean Rec.709 luminance equals noon.diffuse.ktx2's",
    "generator": "scripts/blender/lookdev_ibl_keyframes.py",
    "generatorSha256": bake.sha256_file(pathlib.Path(__file__).resolve()),
    "blender": bpy.app.version_string,
    "render": {"engine": "CYCLES", "device": "CPU", "width": WIDTH, "height": HEIGHT, "samples": SAMPLES, "seed": SEED},
    "normalisedTo": {"file": "noon.diffuse.ktx2", "meanLuminance": round(noon["mean"], 6)},
    "specularBase": 256, "samples": 128,
    "keyframes": entries,
    "files": {f"{k}.{m}.ktx2": bake.sha256_file(OUT / f"{k}.{m}.ktx2") for k in KEYFRAMES for m in ("diffuse", "specular")},
    "float16": counts,
}
META.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")
