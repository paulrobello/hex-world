"""desert_base: hex column (soil skirt) + desert cap. Scripted route (PRD §11.1), refs desert/ref-1, ref-2.

The same border ring, seam contract, skirt and pivot as meadow_base. The cap is one mesh in three slots,
split along two wavy contours (`_desert_ground.contours`):
- rim (`grass`, untinted, masks): the outer 1.0-2.4 m, identical to meadow_base_cap at every border;
- edge (`grass`, COLOR_0): turns from the meadow's green to dry straw;
- sand (`sand`, COLOR_0): starts as the same straw, opens into rippled sand, and rises in two long
  dunes that die out before the outer `_desert_ground.FLAT` metres, where the desert_desert_edge pieces lie."""
import math
import os
import pathlib
import random
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lib import bake, budgets, collider, export, geom, hexgeo, lod, materials, scene, uv

import _desert_ground
import _terrain

PIECE = "desert_base"
SPACING = (0.84, 1.8, None)
CONTOUR_STEP = (0.72, 1.7, 4.8)
SKIRT_ROWS = (4, 2, 1)
MASK_SIZE = 1024  # 32 px/m over the 32 m square (D2)
# LOD2 keeps the dunes' shape with a few points on each: centre, crest ends and flanks.
LOD2_DUNE = ((0, 0), (0.5, 0), (-0.5, 0), (0, 0.5), (0, -0.5), (0.95, 0), (-0.95, 0), (0, 0.95), (0, -0.95))
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
scene.reset_scene(PIECE)
random.seed(PIECE)
_desert_ground.check_means()


def relief(x, y):
    return float(_desert_ground.relief(x, y))


def contour(which, step):
    """Points on contour `which` (0 rim, 1 change, 2 sand), about `step` m apart."""
    n = max(12, int(round(6 * 2 * hexgeo.HEX_R * 0.85 / step)))
    pts = []
    for i in range(n):
        phi = 2 * math.pi * (i + 0.5) / n
        ux, uy = math.cos(phi), math.sin(phi)
        reach = max(ux * math.cos(math.radians(-60 * k)) + uy * math.sin(math.radians(-60 * k)) for k in range(6))
        r = (hexgeo.APOTHEM - float(_desert_ground.contours(np.float64(phi))[which])) / reach
        pts.append((r * ux, r * uy))
    return pts


def level_ring(n):
    """LOD1 and LOD2's ring where the level border ends, `n` points a side: without it, triangles climb to the
    dunes from the last contour and rise through the overlay pieces (kit_gate desert_edge_covers_the_base_rim)."""
    r = (hexgeo.APOTHEM - _desert_ground.FLAT) / math.cos(math.radians(30))
    c = [(r * math.cos(math.radians(30 + 60 * k)), r * math.sin(math.radians(30 + 60 * k))) for k in range(6)]
    return [(a[0] + (b[0] - a[0]) * t / n, a[1] + (b[1] - a[1]) * t / n)
            for a, b in zip(c, c[1:] + c[:1]) for t in range(n)]


def lines_at(x, y):
    return _desert_ground.contours(np.arctan2(y, x))


def zone(x, y):
    """0 rim, 1 edge, 2 sand for a cap point (a face centroid)."""
    d = hexgeo.dist_to_border(x, y)
    rim, change, _ = _desert_ground.contours(np.float64(math.atan2(y, x)))
    return 0 if d < rim else (1 if d < change else 2)


def interior(i, spacing, cstep):
    if spacing:
        pts = []
        for x, y in hexgeo.lattice_points(spacing, spacing * 0.5):
            d = hexgeo.dist_to_border(x, y)
            gap = min(abs(d - float(c)) for c in _desert_ground.contours(np.float64(math.atan2(y, x))))
            if i:
                gap = min(gap, abs(d - _desert_ground.FLAT))
            if gap > 0.42 * spacing:
                pts.append((x, y))
        return pts
    pts = [(-7.0, -2.6), (7.4, -0.6), (-4.4, -6.6), (5.6, 6.0)]
    for cx, cy, a, b, yaw, _ in _desert_ground.DUNES:
        c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
        for u, v in LOD2_DUNE:
            x, y = cx + a * u * c - b * v * s, cy + a * u * s + b * v * c
            if hexgeo.dist_to_border(x, y) > 5.0 and all(math.hypot(x - p, y - q) > 1.3 for p, q in pts):
                pts.append((x, y))
    return pts


root = scene.empty(PIECE)
slot_mats = [materials.pbr_material(f"{PIECE}_rim", materials.srgb("#4f7d32"), 0.9),
             materials.pbr_material(f"{PIECE}_edge", materials.srgb("#a08a4c"), 0.9),
             materials.pbr_material(f"{PIECE}_sand", materials.srgb("#e0c391"), 0.9)]
skirt_mat = materials.pbr_material(f"{PIECE}_skirt", materials.srgb("#6b4a2f"), 0.95)
ring = hexgeo.border_ring(hexgeo.BORDER_SUBDIV)
lods, zone_faces = [], []
for i, (spacing, cstep, rows) in enumerate(zip(SPACING, CONTOUR_STEP, SKIRT_ROWS)):
    lines = [p for which in range(3 if spacing else 2) for p in contour(which, cstep)]
    lines += level_ring((0, 7, 3)[i]) if i else []
    cap = geom.cdt_cap(f"{PIECE}_lod{i}_cap", ring, interior(i, spacing, cstep) + lines, relief)
    geom.set_cap_normals(cap, _desert_ground.slope)
    uv.planar_cap_uv(cap)
    for m_ in slot_mats:
        cap.data.materials.append(m_)
    counts = [0, 0, 0]
    for p in cap.data.polygons:
        # A face with a corner on the border is always rim: the seam joint contract.
        at_border = any(hexgeo.dist_to_border(*cap.data.vertices[v].co.xy) < 1e-4 for v in p.vertices)
        p.material_index = 0 if at_border else zone(p.center.x, p.center.y)
        counts[p.material_index] += 1
    zone_faces.append(counts)
    sk = geom.skirt(f"{PIECE}_lod{i}_skirt", ring, hexgeo.LEVEL_STEP, rows)
    sk.data.uv_layers.new(name="UVMap")
    for d in sk.data.uv_layers["UVMap"].data:
        d.uv = (0.005, 0.005)
    sk.data.materials.append(skirt_mat)
    body = geom.join([cap, sk], f"{PIECE}_lod{i}")
    lod.triangulate(body)
    body.parent = root
    lods.append(body)
lod.assert_border_identical(lods)
tris = [geom.tri_count(o) for o in lods]
top = max(v.co.z for v in lods[0].data.vertices)
flat = max(abs(v.co.z) for o in lods for v in o.data.vertices
           if v.co.z > -0.5 and hexgeo.dist_to_border(*v.co.xy) < _desert_ground.FLAT)
print(f"{PIECE}: tris per LOD {tris}, faces rim/edge/sand {zone_faces}, dune top {top:.3f} m, outer band {flat:.5f}")
budgets.check(tris, "base", PIECE)
assert top < 1.7 and flat == 0.0, (top, flat)

col = collider.collider_from(lods[2], "hull", f"{PIECE}_collider")
col.parent = root
# Six prop anchors, as meadow_base: alternating inner and outer rings, on the surface.
for n in range(6):
    a = math.radians(60 * n + 30 + random.uniform(-10.0, 10.0))
    r = (5.5 if n % 2 else 8.5) + random.uniform(-0.75, 0.75)
    x, y = r * math.cos(a), r * math.sin(a)
    export.add_socket(f"anchor-prop-{n}", (x, y, relief(x, y)), root, kind="prop", radius=2.0)

ao_stats = None
if not skip_bake:
    bake.setup_cycles(samples=64)
    ao = bake.new_image(f"{PIECE}.ao", MASK_SIZE, non_color=True)
    bake.bake_to(lods[0], "AO", ao, margin=12)
    ao_png = bake.save_png(ao, str(out / f"{PIECE}.ao.tmp.png"))
    # Texel centres in Blender pixel order (row 0 = V 0): x = 32U - 16, y = 32V - 16.
    c = (np.arange(MASK_SIZE, dtype=np.float64) + 0.5) / MASK_SIZE * 2 * hexgeo.HEX_R - hexgeo.HEX_R
    xs, ys = (v.ravel() for v in np.meshgrid(c, c))
    dist = _desert_ground.border_distance(xs, ys)
    phi_lines = lines_at(xs, ys)
    snow, wet = _desert_ground.masks_field(dist, phi_lines)
    # On the rim, meadow_base's masks exactly (porosity 0.7 - 0.2 swell).
    s = _desert_ground.field(dist, *phi_lines)[3]
    wet = wet + (0.7 - 0.2 * _terrain.undulation(xs, ys, np) - 0.6) * (1.0 - s)
    png = bake.make_masks(MASK_SIZE, snow.astype(np.float32), wet.astype(np.float32), 0.0, ao_png,
                          str(out / f"{PIECE}.masks.png"))
    os.remove(ao_png)
    _, px = bake.load_png(png)
    inside = dist > 0.5
    a = px[inside, 3]
    ao_stats = {"texels": int(inside.sum()), "min": float(a.min()), "mean": float(a.mean()),
                "p01": float(np.percentile(a, 1)), "snowMin": float(px[inside, 0].min()),
                "wetMin": float(px[inside, 1].min()), "wetMax": float(px[inside, 1].max())}
    print(f"{PIECE}: masks over the hex footprint {ao_stats}")
export.export_glb(root, str(out / f"{PIECE}.glb"))
_desert_ground.add_color0(out / f"{PIECE}.glb", {
    f"{PIECE}_edge": lambda x, y: _desert_ground.slot_color("grass", x, y, lines_at(x, y)),
    f"{PIECE}_sand": lambda x, y: _desert_ground.slot_color("sand", x, y, lines_at(x, y))})
export.write_export_report(str(out / "export-report.json"), root, PIECE, __file__)
bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                       device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                       channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                       texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE), maskStats=ao_stats,
                       capFacesPerSlot=zone_faces, duneTopM=round(top, 4), skipped=skip_bake)
