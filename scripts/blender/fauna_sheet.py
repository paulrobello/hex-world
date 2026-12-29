"""Textured vs-reference sheets for the boid fauna pieces (bird_starling, bird_goldfinch, bird_gull, fish_trout).

Usage: "$BLENDER" -b --factory-startup --python-exit-code 1 -P scripts/blender/fauna_sheet.py -- <piece>

Imports the staged GLB (target/kit-stage/<piece>/), binds the stage PNGs (albedo, normal, ORM) to a
Principled material, renders EEVEE stills (Standard view transform, grey studio world, one sun) and
writes side-by-side sheets beside the approved references as JPEG q85, at most 1024 px wide, into
assets-source/kit/<piece>/renders/vs_*.jpg. Evidence only: the in-engine look is judged in engine.

Birds (root extras `form` "bird": bird_starling, bird_goldfinch): vs_ref1_glide.jpg (ref-1 | glide pose
| flap-up pose) and vs_ref3_perch.jpg (ref-3 | perched pose, three-quarter and profile), the flap and
fold computed from TEXCOORD_1 with the contract in the generator's docstring (root extras `boid`); a
songbird other than the starling also gets vs_starling.jpg, itself beside the committed starling at real
size (see `pair`). fish_trout: vs_ref3_palettes.jpg (ref-3 |
the ocean palette above the river palette, profile, head to the left, as in the reference). Another
fish (fish_mackerel, one palette) gets vs_ref3_profile.jpg and vs_trout.jpg instead (see
`fish_second`). All also get play_distance.jpg: the piece rendered a few dozen px across and upscaled
nearest-neighbour, as a silhouette and colour check at the size boids are drawn."""
import json
import math
import pathlib
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from lib import bake, gate

REPO = pathlib.Path(__file__).resolve().parents[2]
PIECE = sys.argv[sys.argv.index("--") + 1]
STAGE = REPO / "target" / "kit-stage" / PIECE
OUT = REPO / "assets-source" / "kit" / PIECE / "renders"
TMP = REPO / "target" / "kit-renders" / PIECE / "sheet"
PANEL = 512


def material(name, uv_offset=(0.0, 0.0), piece=PIECE, maps=STAGE):
    m = bpy.data.materials.new(name)
    nt = m.node_tree
    N, L = nt.nodes, nt.links
    bsdf = next(n for n in N if n.type == "BSDF_PRINCIPLED")
    tc = N.new("ShaderNodeTexCoord")
    mp = N.new("ShaderNodeMapping")
    mp.inputs["Location"].default_value = (uv_offset[0], uv_offset[1], 0.0)
    L.new(tc.outputs["UV"], mp.inputs["Vector"])

    def tex(ch, non_color):
        t = N.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(str(maps / f"{piece}.{ch}.png"), check_existing=True)
        t.image.colorspace_settings.name = "Non-Color" if non_color else "sRGB"
        t.interpolation = "Cubic"
        L.new(mp.outputs["Vector"], t.inputs["Vector"])
        return t

    alb, nrm, orm = tex("albedo", False), tex("normal", True), tex("orm", True)
    sep = N.new("ShaderNodeSeparateColor")
    L.new(orm.outputs["Color"], sep.inputs["Color"])
    mul = N.new("ShaderNodeMix")
    mul.data_type = "RGBA"
    mul.blend_type = "MULTIPLY"
    ins = {s.identifier: s for s in mul.inputs}
    ins["Factor_Float"].default_value = 1.0
    L.new(alb.outputs["Color"], ins["A_Color"])
    L.new(sep.outputs["Red"], ins["B_Color"])
    L.new(next(s for s in mul.outputs if s.identifier == "Result_Color"), bsdf.inputs["Base Color"])
    L.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    L.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = N.new("ShaderNodeNormalMap")
    L.new(nrm.outputs["Color"], nm.inputs["Color"])
    L.new(nm.outputs["Normal"], bsdf.inputs["Normal"])
    return m


def setup_scene():
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.render.resolution_x = s.render.resolution_y = PANEL
    s.render.film_transparent = False
    s.render.use_stamp_date = False
    s.render.use_stamp_render_time = False
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format = "PNG"
    w = bpy.data.worlds.new("sheet_world")
    w.color = (0.42, 0.42, 0.43)
    bg = w.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.42, 0.42, 0.43, 1.0)
        bg.inputs["Strength"].default_value = 0.9
    s.world = w
    sun = bpy.data.objects.new("sheet_sun", bpy.data.lights.new("sheet_sun", "SUN"))
    sun.data.energy = 3.2
    sun.rotation_euler = (math.radians(40), math.radians(-25), math.radians(35))
    s.collection.objects.link(sun)
    cam = bpy.data.objects.new("sheet_cam", bpy.data.cameras.new("sheet_cam"))
    cam.data.type = "ORTHO"
    s.collection.objects.link(cam)
    s.camera = cam
    return cam


def aim(cam, target, direction, scale):
    d = Vector(direction).normalized()
    cam.location = Vector(target) + d * 2.0
    cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    cam.data.ortho_scale = scale
    cam.data.clip_end = 10.0


def render(path):
    bpy.context.scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    return bake.load_png(path)


def motion(obj):
    """Per-vertex (U, V) weights from TEXCOORD_1 (the importer flips V back, so V = 1 - v)."""
    me = obj.data
    lay = me.uv_layers[1].data
    w = np.zeros((len(me.vertices), 2))
    for loop in me.loops:
        u, v = lay[loop.index].uv
        w[loop.vertex_index] = (u, 1.0 - v)
    return w


def pose(obj, base, w, extras, mode, theta=0.0):
    """Apply the boid contract (flap or fold) to the LOD0 mesh, in Blender coordinates
    (creature x = X, forward f = -Y, up = Z)."""
    h = extras["hinge"]
    hx, hz = h["x"], h["y"]
    co = base.copy()
    leg = (w[:, 0] > 0.5) & (w[:, 1] > 0.5)  # bird_gull's legs: drawn on the perch only
    wing = (w[:, 0] > 0.0) & ~leg
    if mode == "flap":
        co[leg] = 0.0
    x, y, z = co[wing, 0], co[wing, 1], co[wing, 2]
    s = np.sign(x)
    dx, dz = np.abs(x) - hx, z - hz
    if mode == "flap":
        nx = hx + dx * math.cos(theta) - dz * math.sin(theta)
        nz = hz + dx * math.sin(theta) + dz * math.cos(theta)
        co[wing, 0], co[wing, 2] = s * nx, nz
    elif mode == "fold" and extras["fold"].get("mode") == "sweep":
        # bird_gull's sweep fold (its generator's docstring): the span back along the flank.
        fo = extras["fold"]
        t = math.radians(fo["rollDeg"])
        vx, vy, vz = dx, dz, -y - fo["f0"]
        co[wing, 0] = s * (fo["x"] - fo["in"] * vx + vy * math.cos(t) + fo["chord"] * vz * math.sin(t))
        co[wing, 2] = fo["y"] + fo["rise"] * vx + vy * math.sin(t) - fo["chord"] * vz * math.cos(t)
        co[wing, 1] = -(fo["front"] - fo["k"] * vx)
    elif mode == "fold":
        k, back, r = extras["fold"]["k"], extras["fold"]["back"], math.radians(extras["fold"]["rollDeg"])
        dx, dz = dx * k, dz * k
        co[wing, 0] = s * (hx + dx * math.cos(r) - dz * math.sin(r))
        co[wing, 2] = hz + dx * math.sin(r) + dz * math.cos(r)
        co[wing, 1] = y + back * w[wing, 0]
    obj.data.vertices.foreach_set("co", co.ravel())
    obj.data.update()


def load(path):
    """An image file as float RGB (h, w, 3), top row first."""
    img = bpy.data.images.load(str(path), check_existing=False)
    img.colorspace_settings.name = "Non-Color"
    a = np.empty(img.size[0] * img.size[1] * 4, np.float32)
    img.pixels.foreach_get(a)
    return a.reshape(img.size[1], img.size[0], 4)[::-1, :, :3]


def resize(a, h):
    """Bilinear resize of (H, W, 3) to height h."""
    H, W = a.shape[:2]
    w = round(W * h / H)
    ys, xs = np.linspace(0, H - 1, h), np.linspace(0, W - 1, w)
    y0, x0 = np.floor(ys).astype(int), np.floor(xs).astype(int)
    y1, x1 = np.minimum(y0 + 1, H - 1), np.minimum(x0 + 1, W - 1)
    fy, fx = (ys - y0)[:, None, None], (xs - x0)[None, :, None]
    top = a[y0][:, x0] * (1 - fx) + a[y0][:, x1] * fx
    bot = a[y1][:, x0] * (1 - fx) + a[y1][:, x1] * fx
    return top * (1 - fy) + bot * fy


def sheet(panels, name):
    """Panels (top-row-first float RGB) side by side with a 6 px gap, scaled to at most 1024 wide."""
    h = PANEL
    ps = [resize(p, h) if p.shape[0] != h else p for p in panels]
    gap = np.full((h, 6, 3), 0.15, np.float32)
    row = ps[0]
    for p in ps[1:]:
        row = np.concatenate([row, gap, p], 1)
    if row.shape[1] > 1024:
        row = resize(row, h * 1024 // row.shape[1])
    hh, ww = row.shape[:2]
    rgba = np.concatenate([row[::-1], np.ones((hh, ww, 1), np.float32)], -1)
    img = bpy.data.images.new(name, ww, hh, alpha=True)
    img.colorspace_settings.name = "Non-Color"
    img.pixels.foreach_set(np.ascontiguousarray(rgba, np.float32).ravel())
    OUT.mkdir(parents=True, exist_ok=True)
    img.file_format = "JPEG"
    path = OUT / f"{name}.jpg"
    img.save(filepath=str(path), quality=85)
    print(f"sheet {path} {ww}x{hh}")


def panel(path):
    a = bake.load_png(path)[1].reshape(PANEL, PANEL, 4)[::-1, :, :3]
    return a


TINY = 64


def tiny(path, target, direction, scale):
    """A play-distance still: rendered at TINY px square (the creature a few dozen px across, as
    boids are drawn) and upscaled nearest-neighbour to PANEL. A silhouette and colour check only:
    Blender's texture filtering approximates, not reproduces, the KTX2 mips."""
    s = bpy.context.scene
    s.render.resolution_x = s.render.resolution_y = TINY
    aim(cam, target, direction, scale)
    a = render(path)[1].reshape(TINY, TINY, 4)[::-1, :, :3]
    s.render.resolution_x = s.render.resolution_y = PANEL
    k = PANEL // TINY
    return np.repeat(np.repeat(a, k, 0), k, 1)


STARLING = "bird_starling"


def pair(lod0, base, w, extras):
    """vs_starling.jpg for a second bird: it (right, or in front) beside bird_starling (its committed
    GLB and maps), both at real size so at the one display scale the boids share: gliding seen from
    the strategic camera, perched in profile with their feet on one line, and both a few dozen px
    across. The glide is the shader's gliding angle (0.12 rad)."""
    kit = REPO / "assets" / "kit" / "p1" / STARLING
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(kit / f"{STARLING}.glb"))
    new = [o for o in bpy.data.objects if o not in before]
    sroot = next(o for o in new if o.name == STARLING)
    sextras = json.loads(sroot["boid"])
    slod0 = next(o for o in new if o.name.endswith("_lod0"))
    for o in new:
        if o.type == "MESH" and o is not slod0:
            o.hide_render = True
    slod0.data.materials.clear()
    slod0.data.materials.append(material("sheet_starling", piece=STARLING, maps=kit))
    sbase = np.empty(len(slod0.data.vertices) * 3)
    slod0.data.vertices.foreach_get("co", sbase)
    sbase = sbase.reshape(-1, 3)
    sw = motion(slod0)
    pose(lod0, base, w, extras, "flap", 0.12)
    pose(slod0, sbase, sw, sextras, "flap", 0.12)
    root.location, sroot.location = (0.25, 0.0, 0.0), (-0.25, 0.0, 0.0)
    top = (0.35, 0.25, 1.0)
    far = tiny(TMP / "pair_far.png", (0.0, 0.0, 0.0), top, 1.28)
    aim(cam, (0.0, 0.0, 0.0), top, 0.95)
    render(TMP / "pair_glide.png")
    pose(lod0, base, w, extras, "fold")
    pose(slod0, sbase, sw, sextras, "fold")
    root.location = (0.0, -0.13, extras["pivotToFeetM"])
    sroot.location = (0.0, 0.11, sextras["pivotToFeetM"])
    aim(cam, (0.0, -0.01, 0.03), (1.0, 0.0, 0.05), 0.42)
    render(TMP / "pair_perch.png")
    sheet([panel(TMP / "pair_glide.png"), panel(TMP / "pair_perch.png"), far], "vs_starling")


TROUT = "fish_trout"


def fish_second(lod0):
    """A fish other than the trout (one palette, sea water: fish_mackerel): vs_ref3_profile.jpg (ref-3 |
    profile, head to the left as in the reference | three-quarter from above), vs_trout.jpg (it above
    fish_trout's river palette, the trout's look in play since the sea fish took the ocean water, both at
    real size in profile | side by side from the strategic camera | both a few dozen px across) and
    play_distance.jpg."""
    lod0.data.materials.clear()
    lod0.data.materials.append(material("sheet_fish"))
    aim(cam, (0.0, 0.0, 0.0), (1.0, 0.0, 0.0), 0.46)
    render(TMP / "profile.png")
    aim(cam, (0.0, 0.0, 0.0), (0.55, 0.35, 0.75), 0.46)
    render(TMP / "above.png")
    sheet([load(REPO / "assets-source" / "refs" / "fish" / "ref-3.jpg"), panel(TMP / "profile.png"),
           panel(TMP / "above.png")], "vs_ref3_profile")
    sheet([tiny(TMP / "far_top.png", (0.0, 0.0, 0.0), (0.3, 0.2, 1.0), 0.64),
           tiny(TMP / "far_side.png", (0.0, 0.0, 0.0), (1.0, -0.2, 0.25), 0.64)], "play_distance")
    kit = REPO / "assets" / "kit" / "p1" / TROUT
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(kit / f"{TROUT}.glb"))
    new = [o for o in bpy.data.objects if o not in before]
    troot = next(o for o in new if o.name == TROUT)
    tlod0 = next(o for o in new if o.name.endswith("_lod0"))
    for o in new:
        if o.type == "MESH" and o is not tlod0:
            o.hide_render = True
    tlod0.data.materials.clear()
    tlod0.data.materials.append(material("sheet_trout", (0.5, 0.0), piece=TROUT, maps=kit))
    root.location, troot.location = (0.0, 0.0, 0.0), (0.0, 0.0, -0.17)
    aim(cam, (0.0, 0.0, -0.085), (1.0, 0.0, 0.0), 0.52)
    render(TMP / "pair_side.png")
    root.location, troot.location = (0.07, 0.0, 0.0), (-0.07, 0.0, 0.0)
    aim(cam, (0.0, 0.0, 0.0), (0.3, 0.2, 1.0), 0.52)
    render(TMP / "pair_top.png")
    far = tiny(TMP / "pair_far.png", (0.0, 0.0, 0.0), (0.3, 0.2, 1.0), 0.64)
    sheet([panel(TMP / "pair_side.png"), panel(TMP / "pair_top.png"), far], "vs_trout")


TMP.mkdir(parents=True, exist_ok=True)
objs = gate.import_glb(str(STAGE / f"{PIECE}.glb"))
root = next(o for o in objs if o.name == PIECE)
extras = json.loads(root["boid"])
lod0 = next(o for o in objs if o.name.endswith("_lod0"))
for o in objs:
    if o.type == "MESH" and o is not lod0:
        o.hide_render = True
cam = setup_scene()
refs = REPO / "assets-source" / "refs"
if extras.get("form") == "bird":
    lod0.data.materials.clear()
    lod0.data.materials.append(material("sheet_bird"))
    base = np.empty(len(lod0.data.vertices) * 3)
    lod0.data.vertices.foreach_get("co", base)
    base = base.reshape(-1, 3)
    w = motion(lod0)
    pose(lod0, base, w, extras, "flap")  # the glide as modelled, bird_gull's legs away
    view = (0.75, -0.55, -0.18)
    # Frames are sized for the songbirds' 0.40 m span; a larger bird (bird_gull) scales them up.
    Z = max(1.0, extras["realSpanM"] / 0.40)
    # Play distance: the 0.40 m span about 40 px across, seen from the tilted strategic camera.
    far = [tiny(TMP / "far_top.png", (0.0, 0.0, 0.0), (0.35, 0.25, 1.0), 0.64 * Z),
           tiny(TMP / "far_side.png", (0.0, 0.0, 0.0), (0.8, -0.4, 0.35), 0.64 * Z)]
    aim(cam, (0.0, 0.0, 0.01 * Z), view, 0.36 * Z)
    render(TMP / "glide.png")
    pose(lod0, base, w, extras, "flap", math.radians(40))
    render(TMP / "flap.png")
    pose(lod0, base, w, extras, "fold")
    far.append(tiny(TMP / "far_perch.png", (0.0, 0.01 * Z, 0.0), (0.8, -0.4, 0.5), 0.64 * Z))
    sheet(far, "play_distance")
    # The perched bird is shorter than its span; a larger bird's frame centres on its folded length
    # (bill tip to wingtips past the tail, about 0.66 m on the gull) rather than on its pivot.
    pz, cy = (1.0, 0.01) if Z == 1.0 else (Z * 0.85, 0.065)
    aim(cam, (0.0, cy * pz if Z == 1.0 else cy, 0.005 * pz), (0.8, -0.45, 0.30), 0.26 * pz)
    render(TMP / "perch.png")
    aim(cam, (0.0, cy * pz if Z == 1.0 else cy, 0.005 * pz), (1.0, 0.0, 0.05), 0.26 * pz)
    render(TMP / "perch_side.png")
    # Each bird's own approved references (root extras `refs`; the songbirds share refs/birds).
    rb = refs / extras.get("refs", "birds")
    sheet([load(rb / "ref-1.jpg"), panel(TMP / "glide.png"), panel(TMP / "flap.png")], "vs_ref1_glide")
    sheet([load(rb / "ref-3.jpg"), panel(TMP / "perch.png"), panel(TMP / "perch_side.png")],
          "vs_ref3_perch")
    if PIECE != STARLING and Z == 1.0:
        pair(lod0, base, w, extras)
elif PIECE != TROUT:
    fish_second(lod0)
else:
    lod0.data.materials.clear()
    lod0.data.materials.append(material("sheet_ocean"))
    river = lod0.copy()
    river.data = lod0.data.copy()
    river.data.materials.clear()
    river.data.materials.append(material("sheet_river", (0.5, 0.0)))
    bpy.context.scene.collection.objects.link(river)
    river.location = (0.0, 0.0, -0.17)
    lod0.location = (0.0, 0.0, 0.0)
    aim(cam, (0.0, 0.0, -0.085), (1.0, 0.0, 0.0), 0.52)
    render(TMP / "palettes.png")
    sheet([load(refs / "fish" / "ref-3.jpg"), panel(TMP / "palettes.png")], "vs_ref3_palettes")
    # Play distance: each 0.40 m fish about 40 px long, from the tilted strategic camera and the side.
    river.location = (0.0, 0.0, -0.17)
    sheet([tiny(TMP / "far_top.png", (0.0, 0.0, -0.085), (0.3, 0.2, 1.0), 0.64),
           tiny(TMP / "far_side.png", (0.0, 0.0, -0.085), (1.0, -0.2, 0.25), 0.64)], "play_distance")
