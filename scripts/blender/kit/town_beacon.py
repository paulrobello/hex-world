"""town_beacon: the striped post with an amber globe at each side of a town crossing (docs/kit/town-contract.md,
"Crossing"; refs assets-source/refs/town_crossing ref-1 for the proportions, ref-3 for the paint and glass only).
Scripted route.

Origin on the pavement's top at the post's axis; the foot runs FOOT_SINK into the stone. The bands are geometry in
the same places in every LOD, not a texture, so no mip mixes them to grey. Light wear is chips cut into LOD0's
facets, in the facet's own plane. The globe is opaque in the kit's material, so its glass is painted: a unique
albedo, paler round the bulb and deeper at the crown and the foot, on UVs by longitude and latitude that every LOD
shares. It is a night emitter: the shader adds base colour x masks B x night x 4, and at B = 1 the tone curve bleaches
amber to pale gold, so B is GLOW. Masks: one 512² atlas over the three LODs, a Cycles AO bake with the pavement as an
occluder and an EMIT hooks bake (as town_lamp)."""
import json
import math
import os
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import bpy
import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from lib import bake, budgets, collider, export, geom, materials, scene, uv
from _house import Mesh, centroid_samples, fill_unbaked

PIECE = "town_beacon"
SIZE, SAMPLES, AO_DIST = 512, 128, 0.35
UV_MARGIN, BAKE_MARGIN = 0.018, 2
FOOT_SINK = 0.01
HEIGHT = 2.60

COLOURS = {"black": ((0.020, 0.020, 0.022), 0.45), "white": ((0.86, 0.85, 0.81), 0.45),
           "glass": ((0.55, 0.17, 0.012), 0.10)}
GLOW = 0.4  # masks B on the globe
HOOKS = {"black": (0.8, 0.15, 0.0), "white": (0.8, 0.15, 0.0), "glass": (0.0, 0.05, GLOW)}
NAMES = list(COLOURS)
SLOTS = [f"{PIECE}_{n}" for n in NAMES]
BLACK, WHITE, GLASS = SLOTS

POST_R = 0.049
BAND_Z0, BAND_H = 0.72, 0.345
BANDS = [BLACK, WHITE, BLACK, WHITE]
BAND_Z1 = BAND_Z0 + BAND_H * len(BANDS)
# Outlines (radius, height) under and over the bands, and the points each coarser LOD keeps.
FOOT = [(0.070, -FOOT_SINK), (0.070, 0.600), (0.0685, 0.628), (0.0645, 0.655), (0.0585, 0.680), (0.0520, 0.702),
        (POST_R, BAND_Z0)]
NECK = [(POST_R, BAND_Z1), (0.055, BAND_Z1 + 0.004), (0.055, 2.232), (0.062, 2.250), (0.086, 2.262), (0.089, 2.270),
        (0.089, 2.312), (0.085, 2.319), (0.055, 2.319)]
FOOT_KEEP = {0: range(7), 1: (0, 1, 3, 5, 6), 2: (0, 1, 6)}
NECK_KEEP = {0: range(9), 1: (0, 2, 4, 6, 8), 2: (0, 2, 6, 8)}
# At 150 m, where LOD1 takes over, the post is 0.8 px wide: a stouter one there stands out a little more from the paving
# (docs/checkpoints/town-beacon, measured at 160 m). It gains nothing from 260 m on, so LOD2 keeps the true width.
SWELL, SWELL_MAX = {0: 1.0, 1: 1.35, 2: 1.0}, 0.11
GLOBE_R = 0.150
GLOBE_Z = HEIGHT - GLOBE_R
GLOBE_FOOT = 2.308  # the globe's lowest ring, inside the collar
SIDES = {0: 16, 1: 10, 2: 5}
GLOBE = {0: (28, 12), 1: (14, 6), 2: (8, 4)}  # segments, rings
GLOBE_PX = (8, 8, 328, 168)  # the globe's rectangle in the atlas (x0, y0, x1, y1): longitude across, latitude up
REST_V0 = 176 / SIZE  # everything else packs above this
# The glass, linear colour: crown, foot, and the paler glow round the bulb (its height as the sine of its latitude, its
# spread and its share).
CROWN, FOOT_GLASS, BULB = (0.56, 0.170, 0.011), (0.42, 0.105, 0.006), (0.80, 0.310, 0.030)
BULB_AT, BULB_SPREAD = -0.10, 0.48
SOFTEN = 0.35  # upward lean of the globe's normals: light carries through glass, so its dark side is not black


def rounder(n):
    """Radius factor that gives an n-sided prism the mean silhouette width of the round post."""
    return math.pi / (n * math.sin(math.pi / n))


def lathe(mesh, prof, n, slot):
    """A solid of revolution about z; a radius of 0 closes it."""
    k_r = rounder(n)
    rings = [[Vector((k_r * r * math.cos(math.tau * k / n), k_r * r * math.sin(math.tau * k / n), z)) for k in range(n)]
             for r, z in prof]
    for a, b, (r1, _) in zip(rings, rings[1:], prof[1:]):
        for k in range(n):
            j = (k + 1) % n
            mesh.face([a[k], a[j], b[j], b[k]] if r1 > 0 else [a[k], a[j], b[k]], slot)


def swollen(prof, lod):
    return [(max(r, min(r * SWELL[lod], SWELL_MAX)), z) for r, z in prof]


def chips(n):
    """The paint's wear on LOD0: bites out of the band edges {(edge, facet): [(u, dz)]} and chips inside a band
    {(band, facet): [(u, z)]}, u across the facet in [0, 1] and heights in metres."""
    rng = random.Random(41)
    bites, spots = {}, {}
    for edge, k, up in ((1, 2, 1), (1, 9, -1), (2, 6, 1), (2, 13, -1), (3, 4, -1), (3, 11, 1), (3, 15, 1)):
        w, h = rng.uniform(0.20, 0.34), rng.uniform(0.010, 0.022)
        c = rng.uniform(0.36, 0.62)
        bites[edge, k] = [(c - w, 0.0), (c - 0.55 * w, up * h * rng.uniform(0.45, 0.8)), (c + 0.1 * w, up * h),
                          (c + 0.6 * w, up * h * rng.uniform(0.3, 0.6)), (c + w, 0.0)]
    for band, k, z, s in ((1, 1, 0.060, 1.0), (1, 5, 0.215, 0.7), (1, 12, 0.110, 1.2), (3, 8, 0.250, 1.0),
                          (3, 14, 0.090, 0.8), (3, 3, 0.170, 0.6), (2, 7, 0.120, 0.7), (2, 0, 0.240, 0.8),
                          (0, 10, 0.200, 0.8)):
        r = 0.0058 * s
        width = 2 * POST_R * math.sin(math.pi / n)
        reach = 1.15 * r / width + 0.04  # keeps the chip on its own facet
        c = rng.uniform(reach, 1 - reach)
        spots[band, k] = [(c + r / width * math.cos(a) * f, z + 1.5 * r * math.sin(a) * f)
                          for a, f in ((math.tau * i / 6 + 0.3, rng.uniform(0.65, 1.15)) for i in range(6))]
    return bites, spots


def bands(mesh, n, lod):
    r = POST_R * SWELL[lod] * rounder(n)
    bites, spots = chips(n) if lod == 0 else ({}, {})
    col = [Vector((r * math.cos(math.tau * k / n), r * math.sin(math.tau * k / n), 0.0)) for k in range(n)]
    for i, slot in enumerate(BANDS):
        z0, z1 = BAND_Z0 + i * BAND_H, BAND_Z0 + (i + 1) * BAND_H
        other = WHITE if slot == BLACK else BLACK
        for k in range(n):
            a, b = col[k], col[(k + 1) % n]
            low = [(u, z0 + dz) for u, dz in bites.get((i, k), [])]
            top = [(u, z1 + dz) for u, dz in bites.get((i + 1, k), [])]
            hole = [(u, z0 + z) for u, z in spots.get((i, k), [])]
            loops = [[(0, z0), *low, (1, z0), (1, z1), *reversed(top), (0, z1)]] + ([hole] if hole else [])
            facet(mesh, a, b, loops, slot, other)


def facet(mesh, a, b, loops, slot, other):
    """One facet of a band between the columns `a` and `b`: its outline in `slot` and any chip in `other`, points
    (u across the facet, height). Constrained Delaunay, because bites leave collinear points on the outline."""
    def p(u, z):
        return a.lerp(b, u) + Vector((0, 0, z))
    out = a + b
    if len(loops) == 1 and len(loops[0]) == 4:
        mesh.face([p(*q) for q in loops[0]], slot)
        return
    across = (b - a).length
    pts, edges, n_out = [], [], len(loops[0])
    for loop in loops:
        at = len(pts)
        pts += [Vector((u * across, z)) for u, z in loop]
        edges += [(at + i, at + (i + 1) % len(loop)) for i in range(len(loop))]
    verts, _, faces, orig, _, _ = delaunay_2d_cdt(pts, edges, [], 1, 1e-6)
    assert len(verts) == len(pts), "a chip crosses its facet's outline"
    for f in faces:
        chip = all(min(orig[i]) >= n_out for i in f)
        mesh.face([p(verts[i].x / across, verts[i].y) for i in f], other if chip else slot, expect=out)


def globe(mesh, lod):
    n, m = GLOBE[lod]
    t0 = globe_t0()
    prof = [(GLOBE_R * math.cos(t), GLOBE_Z + GLOBE_R * math.sin(t))
            for t in (t0 + (math.pi / 2 - t0) * i / m for i in range(m))] + [(0.0, HEIGHT)]
    lathe(mesh, prof, n, GLASS)


def round_normals(o):
    """The round post's and globe's own normals, so facets and the cuts in them do not show."""
    me = o.data
    normals = [Vector(c.vector) for c in me.corner_normals]
    centre = Vector((0, 0, GLOBE_Z))
    for f in me.polygons:
        zs = [me.vertices[v].co.z for v in f.vertices]
        glass = me.materials[f.material_index].name.startswith(GLASS)
        if not glass and not (min(zs) >= BAND_Z0 - 1e-4 and max(zs) <= BAND_Z1 + 1e-4):
            continue
        for li in f.loop_indices:
            co = me.vertices[me.loops[li].vertex_index].co
            out = (co - centre).normalized() + Vector((0, 0, SOFTEN)) if glass else Vector((co.x, co.y, 0))
            normals[li] = out.normalized()
    me.normals_split_custom_set(normals)


def build_lod(lod, mats):
    mesh = Mesh(SLOTS)
    n = SIDES[lod]
    lathe(mesh, swollen([FOOT[i] for i in FOOT_KEEP[lod]], lod), n, BLACK)
    bands(mesh, n, lod)
    neck = [NECK[i] for i in NECK_KEEP[lod]]
    lathe(mesh, swollen(neck[:-1], lod) + neck[-1:], n, BLACK)  # the lip under the globe keeps its place
    globe(mesh, lod)
    o = mesh.obj(f"{PIECE}_lod{lod}", mats)
    o.data.shade_smooth()
    o.data.set_sharp_from_angle(angle=math.radians(40.0))
    round_normals(o)
    return o


def set_colours(mats, values):
    for m, v in zip(mats, values):
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*v, 1.0)


def globe_t0():
    """The latitude of the globe's lowest ring."""
    return math.asin((GLOBE_FOOT - GLOBE_Z) / GLOBE_R)


def unwrap(lods):
    """The globe by longitude and latitude in GLOBE_PX, the same texels in every LOD; the rest in one packed atlas."""
    glass = NAMES.index("glass")
    for o in lods:
        o.data.uv_layers.new(name="UVMap")
        for f in o.data.polygons:
            f.select = f.material_index != glass
    scene.select_only(lods)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.uv.smart_project(angle_limit=1.152, island_margin=UV_MARGIN, area_weight=0.2)
    bpy.ops.uv.pack_islands(rotate=True, margin=UV_MARGIN)
    bpy.ops.object.mode_set(mode="OBJECT")
    x0, y0, x1, y1 = GLOBE_PX
    t0 = globe_t0()
    for o in lods:
        me = o.data
        layer = me.uv_layers["UVMap"].data
        for f in me.polygons:
            if f.material_index != glass:
                for li in f.loop_indices:
                    layer[li].uv.y = REST_V0 + layer[li].uv.y * (1.0 - REST_V0)
                continue
            mid = math.atan2(f.center.y, f.center.x) % math.tau
            for li in f.loop_indices:
                p = me.vertices[me.loops[li].vertex_index].co
                turn = mid  # the pole takes its triangle's own longitude
                if math.hypot(p.x, p.y) > 1e-6:
                    turn += (math.atan2(p.y, p.x) - mid + math.pi) % math.tau - math.pi
                t = math.asin(max(-1.0, min(1.0, (p.z - GLOBE_Z) / GLOBE_R)))
                layer[li].uv = ((x0 + (x1 - x0) * turn / math.tau) / SIZE,
                                (y0 + (y1 - y0) * (t - t0) / (math.pi / 2 - t0)) / SIZE)


def glass_density(o):
    """Median texels per metre over the globe's faces (kit_gate holds LOD0's to 256)."""
    me, layer, found = o.data, o.data.uv_layers["UVMap"].data, []
    for f in me.polygons:
        if f.material_index == NAMES.index("glass"):
            p, q, r = (layer[li].uv for li in f.loop_indices)
            found.append(math.sqrt(abs((q - p).cross(r - p)) / 2 * SIZE * SIZE / f.area))
    return round(float(np.median(found)), 1)


def glass_noise(rng, turn, lat, across, up):
    """Smooth value noise in [-1, 1] that closes round the globe, `across` cells round and `up` cells high."""
    grid = rng.uniform(-1.0, 1.0, (up + 2, across))
    x, y = turn * across, lat * up
    i, j = np.floor(x).astype(int), np.clip(np.floor(y).astype(int), 0, up)
    fx, fy = x - i, y - j
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    low = grid[j, i % across] * (1 - fx) + grid[j, (i + 1) % across] * fx
    high = grid[j + 1, i % across] * (1 - fx) + grid[j + 1, (i + 1) % across] * fx
    return low * (1 - fy) + high * fy


def write_glass(out):
    """The globe's albedo: the tones by latitude, faint mottling and a light dust toward the crown. Texels outside
    GLOBE_PX repeat its nearest one, so no mip mixes another colour in."""
    x0, y0, x1, y1 = GLOBE_PX
    ys, xs = np.mgrid[0:SIZE, 0:SIZE] + 0.5
    turn = (np.clip(xs, x0, x1) - x0) / (x1 - x0)
    lat = (np.clip(ys, y0, y1) - y0) / (y1 - y0)
    height = np.sin(globe_t0() + (math.pi / 2 - globe_t0()) * lat)
    rng = np.random.default_rng(7)
    calm = 1 - height**2  # the noise cells close up toward the pole
    mottle = calm * (0.6 * glass_noise(rng, turn, lat, 9, 5) + 0.4 * glass_noise(rng, turn, lat, 26, 12))
    at = height + 0.10 * mottle
    up = ((at + 1) / 2)[..., None]
    body = np.array(FOOT_GLASS) * (1 - up) + np.array(CROWN) * up
    glow = np.exp(-(((at - BULB_AT) / BULB_SPREAD) ** 2))[..., None]
    lin = body * (1 - glow) + np.array(BULB) * glow
    lin *= (1.0 + 0.10 * mottle)[..., None]
    patches = np.clip(0.55 + 0.9 * calm * glass_noise(rng, turn, lat, 18, 14), 0, 1)
    dust = 0.16 * np.clip((height - 0.45) / 0.5, 0, 1) * patches
    lin = lin * (1 - dust[..., None]) + np.array([0.52, 0.42, 0.28]) * dust[..., None]
    srgb = np.where(lin <= 0.0031308, 12.92 * lin, 1.055 * lin ** (1 / 2.4) - 0.055)
    rgba = np.concatenate([srgb, np.ones((SIZE, SIZE, 1))], -1).reshape(-1, 4)
    bake.write_png(SIZE, rgba, str(out / f"{PIECE}.albedo.png"), non_color=False)


def bake_masks(out, lods, mats):
    bake.setup_cycles(samples=SAMPLES)
    scn = bpy.context.scene
    scn.world = scn.world or bpy.data.worlds.new(PIECE)  # reset_scene leaves no world
    scn.world.light_settings.distance = AO_DIST
    bpy.ops.mesh.primitive_plane_add(size=6.0, location=(0, 0, 0))
    ground = bpy.context.object
    ao = bake.new_image(f"{PIECE}.ao", SIZE, non_color=True)
    hooks = bake.new_image(f"{PIECE}.hooks", SIZE, non_color=True)
    for i, o in enumerate(reversed(lods)):  # LOD0 last: the LODs share the globe's texels and keep its AO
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
    m, filled = fill_unbaked(m, lods, SIZE, [HOOKS[n] for n in NAMES])
    png = bake.write_png(SIZE, m, str(out / f"{PIECE}.masks.png"))
    m = bake.load_png(png)[1]
    on = m[:, 1] > 0.01
    samples = centroid_samples(lods, m, SIZE, SLOTS, PIECE)
    stats = {"aoMean": float(m[on, 3].mean()), "aoP05": float(np.percentile(m[on, 3], 5)),
             "nightTexels": int((m[:, 2] > 0.2).sum()),
             "coverage": float(on.mean()), "filledTexels": filled, "centroids": samples}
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
    foot = max(math.hypot(v.co.x, v.co.y) for o in lods for v in o.data.vertices if v.co.z < BAND_Z0)
    top = [max(v.co.z for v in o.data.vertices) for o in lods]
    assert foot <= 0.15 and all(abs(t - HEIGHT) < 1e-4 for t in top), (foot, top)  # the contract's foot and height
    unwrap(lods)
    density = {o.name: uv.measure_texel_density(o, SIZE) for o in lods}
    signature = bake.receiver_signature(lods)
    glass = [glass_density(o) for o in lods]
    print(f"{PIECE}: glass px/m {glass}, masks {[round(d['median']) for d in density.values()]}")
    assert glass[0] >= 256, glass
    write_glass(out)
    stats = None if skip_bake else bake_masks(out, lods, mats)
    for o in lods:
        o.parent = root
    # The walker is stopped by the post's foot; the globe is over its head.
    post = Mesh(SLOTS)
    ring = [Vector((0.08 * math.cos(math.tau * k / 8), 0.08 * math.sin(math.tau * k / 8), 0)) for k in range(8)]
    for z in (0.0, HEIGHT):
        post.face([p + Vector((0, 0, z)) for p in ring], BLACK, expect=Vector((0, 0, 1 if z else -1)))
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
                           channels={"albedo": {"size": SIZE, "colorspace": "srgb"},
                                     "masks": {"size": SIZE, "colorspace": "linear"}},
                           masksDensityPxPerM=density, glassDensityPxPerM=glass,
                           maskStats=stats, lodTris=tris, skipped=skip_bake,
                           beacon={"heightM": HEIGHT, "footRadiusM": round(foot, 4), "globeRadiusM": GLOBE_R,
                                   "globeCentreY": GLOBE_Z, "bandHeightM": BAND_H, "glowB": GLOW})
    print(json.dumps({"piece": PIECE, "tris": tris, "footM": round(foot, 4)}))


main()
