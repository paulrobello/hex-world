"""tundra_base: hex column (soil skirt) + tundra cap. Scripted route (PRD §11.1), refs tundra/ref-1, ref-2.

The same border ring, seam contract, skirt and pivot as meadow_base, and tundra_base's three slots, split
along two wavy contours (`_tundra_ground.contours`):
- rim (`grass`, untinted, masks): the outer 0.7-1.6 m, identical to meadow_base_cap at every border;
- edge (`grass`, COLOR_0): turns from the meadow's green to a dull olive;
- moss (`moss`, COLOR_0): starts as the same olive, opens into the mottled moss, and rises in hummocks up to a
  person's knee round shallow level hollows, all inside the outer `_tundra_ground.FLAT` metres, where the
  tundra_tundra_edge pieces lie. The old snow in the hollows is runtime scatter (`tundra_snow`)."""
import math
import os
import pathlib
import random
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lib import bake, budgets, collider, export, geom, hexgeo, lod, materials, scene, uv

import _desert_ground as D
import _terrain
import _tundra_ground

PIECE = "tundra_base"
SPACING = (0.86, 1.8, None)
CONTOUR_STEP = (0.72, 1.7, 4.8)
SKIRT_ROWS = (4, 2, 1)
MASK_SIZE = 1024  # 32 px/m over the 32 m square (D2)
PAN_POINTS = (18, 12, 6)  # the ring round each level hollow, in every LOD: snow lies on it
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
scene.reset_scene(PIECE)
random.seed(PIECE)
_tundra_ground.check_means()


def relief(x, y):
    return float(_tundra_ground.relief(x, y))


def contour(which, step):
    """Points on contour `which` (0 rim, 1 change, 2 moss), about `step` m apart."""
    n = max(12, int(round(6 * 2 * hexgeo.HEX_R * 0.85 / step)))
    pts = []
    for i in range(n):
        phi = 2 * math.pi * (i + 0.5) / n
        ux, uy = math.cos(phi), math.sin(phi)
        reach = max(ux * math.cos(math.radians(-60 * k)) + uy * math.sin(math.radians(-60 * k)) for k in range(6))
        r = (hexgeo.APOTHEM - float(_tundra_ground.contours(np.float64(phi))[which])) / reach
        pts.append((r * ux, r * uy))
    return pts


def level_ring(n):
    """LOD1 and LOD2's ring where the level border ends: without it, triangles climb to the hummocks from the last
    contour and rise through the overlay pieces (kit_gate tundra_edge_covers_the_base_rim)."""
    r = (hexgeo.APOTHEM - _tundra_ground.FLAT) / math.cos(math.radians(30))
    c = [(r * math.cos(math.radians(30 + 60 * k)), r * math.sin(math.radians(30 + 60 * k))) for k in range(6)]
    return [(a[0] + (b[0] - a[0]) * t / n, a[1] + (b[1] - a[1]) * t / n)
            for a, b in zip(c, c[1:] + c[:1]) for t in range(n)]


def lines_at(x, y):
    return _tundra_ground.contours(np.arctan2(y, x))


def zone(x, y):
    """0 rim, 1 edge, 2 moss for a cap point (a face centroid)."""
    d = hexgeo.dist_to_border(x, y)
    rim, change, _ = _tundra_ground.contours(np.float64(math.atan2(y, x)))
    return 0 if d < rim else (1 if d < change else 2)


def pan_rings(i):
    n = PAN_POINTS[i]
    return [(px + r * math.cos(2 * math.pi * (k + 0.5) / n), py + r * math.sin(2 * math.pi * (k + 0.5) / n))
            for px, py, r in _tundra_ground.PANS for k in range(n)]


def interior(i, spacing):
    if not spacing:
        tops = [(cx, cy) for cx, cy, *_ in _tundra_ground.HUMMOCKS if hexgeo.dist_to_border(cx, cy) > 5.0]
        return pan_rings(i) + tops
    level = hexgeo.APOTHEM - _tundra_ground.FLAT
    pts = pan_rings(i)
    for x, y in hexgeo.lattice_points(spacing, spacing * 0.5):
        d = hexgeo.dist_to_border(x, y)
        gap = min(abs(d - float(c)) for c in _tundra_ground.contours(np.float64(math.atan2(y, x))))
        gap = min(gap, *(abs(math.hypot(x - px, y - py) - r) for px, py, r in _tundra_ground.PANS))
        if i:
            gap = min(gap, abs(hexgeo.APOTHEM - d - level))
        if gap > 0.42 * spacing:
            pts.append((x, y))
    return pts


root = scene.empty(PIECE)
slot_mats = [materials.pbr_material(f"{PIECE}_rim", materials.srgb("#4f7d32"), 0.9),
             materials.pbr_material(f"{PIECE}_edge", materials.srgb("#6f6b2c"), 0.9),
             materials.pbr_material(f"{PIECE}_moss", materials.srgb("#80703f"), 0.9)]
skirt_mat = materials.pbr_material(f"{PIECE}_skirt", materials.srgb("#6b4a2f"), 0.95)
ring = hexgeo.border_ring(hexgeo.BORDER_SUBDIV)
lods, zone_faces = [], []
for i, (spacing, cstep, rows) in enumerate(zip(SPACING, CONTOUR_STEP, SKIRT_ROWS)):
    lines = [p for which in range(3 if spacing else 2) for p in contour(which, cstep)]
    lines += level_ring((0, 7, 5)[i]) if i else []
    cap = geom.cdt_cap(f"{PIECE}_lod{i}_cap", ring, interior(i, spacing) + lines, relief)
    geom.set_cap_normals(cap, _tundra_ground.slope)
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
           if v.co.z > -0.5 and hexgeo.dist_to_border(*v.co.xy) < _tundra_ground.FLAT)
print(f"{PIECE}: tris per LOD {tris}, faces rim/edge/moss {zone_faces}, hummock top {top:.3f} m, outer band {flat:.5f}")
budgets.check(tris, "base", PIECE)
assert top < 0.55 and flat == 0.0, (top, flat)
# Every hollow is level inside its ring in every LOD, so a snow patch lies flat on it.
for o in lods:
    for v in o.data.vertices:
        if v.co.z > -0.5 and any(math.hypot(v.co.x - px, v.co.y - py) < r + 1e-4 for px, py, r in _tundra_ground.PANS):
            assert abs(v.co.z + _tundra_ground.PAN_DEPTH) < 1e-5, (o.name, tuple(v.co))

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
    dist = _tundra_ground.border_distance(xs, ys)
    phi_lines = lines_at(xs, ys)
    snow, wet = _tundra_ground.masks_field(dist, phi_lines)
    # On the rim, meadow_base's masks exactly (porosity 0.7 - 0.2 swell).
    s = _tundra_ground.field(dist, *phi_lines)[3]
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
D.add_color0(out / f"{PIECE}.glb", {
    f"{PIECE}_edge": lambda x, y: _tundra_ground.slot_color("grass", x, y, lines_at(x, y)),
    f"{PIECE}_moss": lambda x, y: _tundra_ground.slot_color("moss", x, y, lines_at(x, y))})
export.write_export_report(str(out / "export-report.json"), root, PIECE, __file__)
bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                       device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                       channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                       texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE), maskStats=ao_stats,
                       capFacesPerSlot=zone_faces, hummockTopM=round(top, 4), skipped=skip_bake)
