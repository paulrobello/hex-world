"""town_lamp: the black cast-iron street lamp of the town pavements (docs/kit/town-contract.md, "Street";
refs assets-source/refs/town_street ref-1 for the whole lamp, ref-3 for the post): a turned post on a bolted
foot, a ladder bar with ball ends and a four-sided glass lantern under a hipped cap. Scripted route.

Origin on the pavement's top at the post's axis; the foot runs FOOT_SINK into the stone. The ladder bar lies
along local x, which is the street on an unturned tile, so it stays out of the walking band. The glass is a night
emitter (masks B = 1). Masks: one 512² atlas over the three LODs, a Cycles AO bake with the pavement
standing in as an occluder and an EMIT hooks bake (as rail_buffer_stop)."""
import json
import math
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import bpy
import numpy as np
from mathutils import Vector

from lib import bake, budgets, collider, export, geom, materials, scene, uv
from _house import Mesh, centroid_samples, fill_unbaked

PIECE = "town_lamp"
MASK_SIZE, SAMPLES, AO_DIST = 512, 128, 0.35
UV_MARGIN, BAKE_MARGIN = 0.012, 2
FOOT_SINK = 0.01
HEIGHT = 3.42

COLOURS = {"iron": ((0.022, 0.022, 0.024), 0.5), "glass": ((0.36, 0.30, 0.20), 0.2)}
HOOKS = {"iron": (0.8, 0.15, 0.0), "glass": (0.0, 0.05, 1.0)}
NAMES = list(COLOURS)
SLOTS = [f"{PIECE}_{n}" for n in NAMES]
IRON, GLASS = SLOTS

# The post's outline (radius, height), foot to lantern seat, and the points each coarser LOD keeps.
POST = [(0.165, -FOOT_SINK), (0.165, 0.030), (0.150, 0.045), (0.118, 0.055), (0.118, 0.165), (0.135, 0.180),
        (0.135, 0.205), (0.112, 0.225), (0.100, 0.240), (0.094, 0.700), (0.104, 0.715), (0.128, 0.735),
        (0.128, 0.760), (0.095, 0.785), (0.088, 0.815), (0.098, 0.830), (0.094, 0.850), (0.062, 0.965),
        (0.072, 0.980), (0.072, 1.000), (0.054, 1.015), (0.046, 2.290), (0.060, 2.305), (0.064, 2.345),
        (0.060, 2.385), (0.048, 2.400), (0.043, 2.440), (0.058, 2.465), (0.052, 2.490), (0.038, 2.515), (0.046, 2.556)]
POST1 = [0, 1, 3, 8, 9, 11, 13, 17, 19, 21, 23, 26, 30]
POST2 = [0, 2, 9, 17, 30]
BAR_Z, BAR_R, BAR_X, BALL_R = 2.345, 0.014, 0.335, 0.027
# Lantern: half widths and heights of its tapered glass box, the frame round it, the cap and the finial.
GLASS_Z0, GLASS_Z1, GLASS_W0, GLASS_W1 = 2.600, 2.930, 0.092, 0.172
FRAME, PROUD = 0.024, 0.010
CAP = [(0.205, 2.925), (0.212, 2.950), (0.085, 3.150), (0.085, 3.185)]
CAP_TOP = (0.060, 3.205)
FINIAL = [(0.040, 3.200), (0.034, 3.235), (0.050, 3.260), (0.046, 3.285), (0.020, 3.305), (0.026, 3.325), (0.0, HEIGHT)]


def lathe(mesh, prof, n, slot, turn=0.5, top=False):
    """A solid of revolution about z; a radius of 0 closes it."""
    def ring(r, z):
        return [Vector((r * math.cos(2 * math.pi * (k + turn) / n), r * math.sin(2 * math.pi * (k + turn) / n), z))
                for k in range(n)]
    rings = [ring(r, z) for r, z in prof]
    for a, b, (r1, _) in zip(rings, rings[1:], prof[1:]):
        for k in range(n):
            j = (k + 1) % n
            mesh.face([a[k], a[j], b[j], b[k]] if r1 > 0 else [a[k], a[j], b[k]], slot)
    if top:
        mesh.face(rings[-1], slot, expect=Vector((0, 0, 1)))


def square(mesh, prof, slot, top=False, bottom=False):
    """Square rings (half width, height) joined up: the lantern's parts, faces square to x and y."""
    rings = [[Vector((sx * w, sy * w, z)) for sx, sy in ((1, -1), (1, 1), (-1, 1), (-1, -1))] for w, z in prof]
    for a, b in zip(rings, rings[1:]):
        for k in range(4):
            j = (k + 1) % 4
            mesh.face([a[k], a[j], b[j], b[k]], slot)
    if top:
        mesh.face(rings[-1], slot, expect=Vector((0, 0, 1)))
    if bottom:
        mesh.face(rings[0], slot, expect=Vector((0, 0, -1)))


def ladder_bar(mesh, n, balls):
    for s in (1, -1):
        def ring(x, r):
            return [Vector((s * x, r * math.cos(2 * math.pi * k / n), BAR_Z + r * math.sin(2 * math.pi * k / n)))
                    for k in range(n)]
        prof = [(0.050, BAR_R), (BAR_X - BALL_R, BAR_R)]
        if balls:
            prof += [(BAR_X - 0.75 * BALL_R, 0.7 * BALL_R), (BAR_X, BALL_R), (BAR_X + 0.75 * BALL_R, 0.65 * BALL_R)]
        else:
            prof = [prof[0], (BAR_X + BALL_R, 1.3 * BAR_R)]
        rings = [ring(*p) for p in prof]
        for a, b in zip(rings, rings[1:]):
            for k in range(n):
                j = (k + 1) % n
                mid = (a[k] + a[j] + b[j] + b[k]) / 4
                mesh.face([a[k], a[j], b[j], b[k]], IRON, expect=Vector((0, mid.y, mid.z - BAR_Z)))
        mesh.face(rings[-1], IRON, expect=Vector((s, 0, 0)))


def width(z):
    return GLASS_W0 + (GLASS_W1 - GLASS_W0) * (z - GLASS_Z0) / (GLASS_Z1 - GLASS_Z0)


def lantern(mesh, lod):
    z0, z1 = GLASS_Z0, GLASS_Z1
    square(mesh, [(width(z0), z0), (width(z1), z1)], GLASS)
    # The seat under the glass and the cap over it.
    seat = [(0.050, 2.550), (width(z0) + PROUD + 0.006, z0 - 0.012), (width(z0) + PROUD + 0.006, z0 + 0.018)]
    square(mesh, seat if lod < 2 else [seat[0], seat[2]], IRON, top=True)
    square(mesh, [CAP[0], CAP[1], CAP[2]] + ([CAP[3], CAP_TOP] if lod < 2 else []), IRON, top=True, bottom=True)
    if lod == 2:
        return
    # Corner bars: an angle iron on each arris, its two outer faces and its returns to the glass.
    for sx in (1, -1):
        for sy in (1, -1):
            def p(z, ax, ay):
                w = width(z)
                return Vector((sx * (w + ax), sy * (w + ay), z))
            lo, hi = z0 + 0.010, z1
            for a, b, n in (((PROUD, PROUD), (PROUD, -FRAME), (sx, 0, 0)), ((PROUD, PROUD), (-FRAME, PROUD), (0, sy, 0)),
                            ((PROUD, -FRAME), (-0.002, -FRAME), (0, -sy, 0)), ((-FRAME, PROUD), (-FRAME, -0.002), (-sx, 0, 0))):
                mesh.face([p(lo, *a), p(lo, *b), p(hi, *b), p(hi, *a)], IRON, expect=Vector(n))
    if lod == 0:  # the top rail under the eaves
        z = z1 - 0.022
        square(mesh, [(width(z) - 0.002, z), (width(z) + PROUD + 0.002, z), (width(z1) + PROUD + 0.002, z1)], IRON)


def bolts(mesh):
    for k in range(4):
        a = math.radians(45 + 90 * k)
        c = Vector((0.141 * math.cos(a), 0.141 * math.sin(a), 0.0))
        lo = [c + Vector((0.017 * math.cos(b), 0.017 * math.sin(b), 0.035)) for b in (math.tau * i / 6 for i in range(6))]
        hi = [c + Vector((0.012 * math.cos(b), 0.012 * math.sin(b), 0.062)) for b in (math.tau * i / 6 for i in range(6))]
        for i in range(6):
            j = (i + 1) % 6
            mesh.face([lo[i], lo[j], hi[j], hi[i]], IRON)
        mesh.face(hi, IRON, expect=Vector((0, 0, 1)))


def build_lod(lod, mats):
    mesh = Mesh(SLOTS)
    if lod == 0:
        lathe(mesh, POST, 14, IRON)
        bolts(mesh)
        ladder_bar(mesh, 8, True)
        lathe(mesh, FINIAL, 10, IRON)
    elif lod == 1:
        lathe(mesh, [POST[i] for i in POST1], 8, IRON)
        ladder_bar(mesh, 4, True)
        lathe(mesh, [FINIAL[i] for i in (0, 2, 4, 6)], 6, IRON)
    else:
        lathe(mesh, [POST[i] for i in POST2], 5, IRON)
        ladder_bar(mesh, 3, False)
        lathe(mesh, [(0.045, CAP[2][1]), (0.0, HEIGHT)], 4, IRON)
    lantern(mesh, lod)
    o = mesh.obj(f"{PIECE}_lod{lod}", mats)
    o.data.shade_smooth()
    o.data.set_sharp_from_angle(angle=math.radians(40.0))
    return o


def set_colours(mats, values):
    for m, v in zip(mats, values):
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*v, 1.0)


def bake_masks(out, lods, mats):
    bake.setup_cycles(samples=SAMPLES)
    scn = bpy.context.scene
    scn.world = scn.world or bpy.data.worlds.new(PIECE)  # reset_scene leaves no world
    scn.world.light_settings.distance = AO_DIST
    bpy.ops.mesh.primitive_plane_add(size=6.0, location=(0, 0, 0))
    ground = bpy.context.object
    ao = bake.new_image(f"{PIECE}.ao", MASK_SIZE, non_color=True)
    hooks = bake.new_image(f"{PIECE}.hooks", MASK_SIZE, non_color=True)
    for i, o in enumerate(lods):
        bake.bake_to(o, "AO", ao, margin=BAKE_MARGIN, clear=i == 0, occluders=(ground,))
    set_colours(mats, [HOOKS[n] for n in NAMES])
    for i, o in enumerate(lods):
        bake.bake_emit_input([], o, "Base Color", hooks, margin=BAKE_MARGIN, clear=i == 0)
    set_colours(mats, [COLOURS[n][0] for n in NAMES])
    bpy.data.objects.remove(ground, do_unlink=True)
    bpy.context.view_layer.update()
    px = {}
    for name, img in (("ao", ao), ("hooks", hooks)):
        png = bake.save_png(img, str(out / f"{PIECE}.{name}.tmp.png"))
        px[name] = bake.load_png(png)[1]
        os.remove(png)
    m = np.concatenate([px["hooks"][:, :3], px["ao"][:, :1]], axis=1)
    m, filled = fill_unbaked(m, lods, MASK_SIZE, [HOOKS[n] for n in NAMES])
    png = bake.write_png(MASK_SIZE, m, str(out / f"{PIECE}.masks.png"))
    m = bake.load_png(png)[1]
    on = m[:, 1] > 0.01
    samples = centroid_samples(lods, m, MASK_SIZE, SLOTS, PIECE)
    stats = {"aoMean": float(m[on, 3].mean()), "aoP05": float(np.percentile(m[on, 3], 5)),
             "nightTexels": int((m[:, 2] > 0.5).sum()), "coverage": float(on.mean()), "filledTexels": filled,
             "centroids": samples}
    print(f"{PIECE}: masks {stats}")
    assert not any(v["unbakedTris"] for v in samples.values()), samples
    return stats


def main():
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(PIECE)
    root = scene.empty(PIECE)
    mats = [materials.pbr_material(s, (*COLOURS[n][0], 1.0), COLOURS[n][1]) for s, n in zip(SLOTS, NAMES)]
    lods = [build_lod(i, mats) for i in range(3)]
    tris = [geom.tri_count(o) for o in lods]
    print(f"{PIECE}: tris per LOD {tris} ({tris[1] / tris[0]:.3f}, {tris[2] / tris[0]:.3f})")
    budgets.check(tris, "prop", PIECE)
    foot = max(math.hypot(v.co.x, v.co.y) for v in lods[0].data.vertices if v.co.z < 1.0)
    reach = max(abs(v.co.y) for v in lods[0].data.vertices)
    assert foot <= 0.18 and reach < 0.32, (foot, reach)  # the contract's base, and clear of the walking band
    uv.atlas_unwrap(lods, margin=UV_MARGIN)
    density = {o.name: uv.measure_texel_density(o, MASK_SIZE) for o in lods}
    signature = bake.receiver_signature(lods)
    stats = None if skip_bake else bake_masks(out, lods, mats)
    for o in lods:
        o.parent = root
    # The walker is stopped by the post's foot, not by the ladder bar over its head.
    post = Mesh(SLOTS)
    lathe(post, [(0.17, 0.0), (0.17, HEIGHT)], 8, IRON, top=True)
    src = post.obj(f"{PIECE}_post", mats)
    col = collider.collider_from(src, "hull", f"{PIECE}_collider")
    bpy.data.objects.remove(src, do_unlink=True)
    bpy.context.view_layer.update()
    col.data.materials.clear()
    col.data.shade_flat()
    layer = col.data.uv_layers.get("UVMap") or col.data.uv_layers.new(name="UVMap")
    for loop in col.data.loops:
        x, y, z = col.data.vertices[loop.vertex_index].co
        layer.data[loop.index].uv = (0.05 * (x + 0.37 * z), 0.05 * (y + 0.61 * z + 0.23 * x))
    col.parent = root
    export.export_glb(root, str(out / f"{PIECE}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, PIECE, __file__)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=SAMPLES, marginPx=BAKE_MARGIN,
                           aoDistanceM=AO_DIST, aoOccluder="pavement plane at z 0",
                           channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}}, masksDensityPxPerM=density,
                           maskStats=stats, lodTris=tris, skipped=skip_bake,
                           lamp={"heightM": HEIGHT, "footRadiusM": round(foot, 4), "acrossStreetReachM": round(reach, 4),
                                 "glassCentreY": round((GLASS_Z0 + GLASS_Z1) / 2, 3)})
    print(json.dumps({"piece": PIECE, "tris": tris}))


main()
