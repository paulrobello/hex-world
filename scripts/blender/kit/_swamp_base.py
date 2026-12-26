"""The swamp's two hex bases, swamp_base and swamp_pool_base: hex column (soil skirt) and peat cap. Scripted
route (PRD 11.1), refs swamp/ref-1, ref-2.

The same border ring, seam contract, skirt and pivot as meadow_base, in slots both bases share, split along
two wavy contours (`_swamp_ground.contours`):
- swamp_rim (`grass`, untinted): the outer 0.9-1.8 m, identical to meadow_base_cap at every border;
- swamp_edge (`grass`, COLOR_0): turns from the meadow's green to near black;
- swamp_peat (`peat`, COLOR_0): moss over peat, drawn by the shader, rising in low mounds;
- swamp_bed (`peat`, COLOR_0; the pool base only): the pools' beds and their wet margin, where neither
  scatter nor grass stands."""
import math
import os
import random

import numpy as np

import _desert_ground as D
import _swamp_ground as S
import _terrain
from lib import bake, budgets, collider, export, geom, hexgeo, lod, materials, scene, uv

SPACING = {"swamp_base": (0.86, 1.8, None), "swamp_pool_base": (1.2, 2.05, None)}
CONTOUR_STEP = (0.72, 1.7, 4.8)
SKIRT_ROWS = (4, 2, 1)
MASK_SIZE = 1024  # 32 px/m over the 32 m square (D2)
# Rings round the pools per LOD: (step along the shore, bed heights over the waterline it follows, and
# distances past the waterline on the bank).
SHORE = ((0.70, (-0.10, 0.0, 0.084), (0.62, 0.95, 1.45)), (1.05, (-0.02, 0.05), (0.85, 1.6)), (4.6, (-0.02,), (0.85,)))


def shore_ring(level, past, step):
    """Points along the pools' outlines where the bed stands `level` m over the waterline, or, with `past`,
    that far outside the discs."""
    pts = []
    for px, pz, r in S.POOLS:
        cx, cy = px, -pz
        n = max(6, int(round(2 * math.pi * (r + (past or 0.0)) / step)))
        for k in range(n):
            a = 2 * math.pi * (k + 0.5) / n
            ux, uy = math.cos(a), math.sin(a)
            if past is None:
                lo, hi = 0.0, r + 1.0
                if float(S.pool_bed(cx + hi * ux, cy + hi * uy)) < S.WATERLINE + level:
                    continue  # another disc's water lies this way
                for _ in range(40):
                    mid = 0.5 * (lo + hi)
                    if float(S.pool_bed(cx + mid * ux, cy + mid * uy)) < S.WATERLINE + level:
                        lo = mid
                    else:
                        hi = mid
                q = hi
            else:
                q = r + past
                if float(S.pool_past(cx + q * ux, cy + q * uy)) < past - 0.02:
                    continue
            p = (cx + q * ux, cy + q * uy)
            if all(math.hypot(p[0] - o[0], p[1] - o[1]) > 0.55 * step for o in pts):
                pts.append(p)
    return pts


def build(piece, generator, out):
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    random.seed(piece)
    pools = piece == "swamp_pool_base"
    facts = S.check()

    def relief(x, y):
        return float(S.relief(piece, x, y))

    def contour(which, step):
        n = max(12, int(round(6 * 2 * hexgeo.HEX_R * 0.85 / step)))
        pts = []
        for i in range(n):
            phi = 2 * math.pi * (i + 0.5) / n
            ux, uy = math.cos(phi), math.sin(phi)
            reach = max(ux * math.cos(math.radians(-60 * k)) + uy * math.sin(math.radians(-60 * k)) for k in range(6))
            r = (hexgeo.APOTHEM - float(S.contours(np.float64(phi))[which])) / reach
            pts.append((r * ux, r * uy))
        return pts

    def level_ring(n):
        """The ring where the level border ends: without it triangles climb from the last contour and rise
        through the overlay pieces (kit_gate swamp_edge_covers_both_base_rims)."""
        r = (hexgeo.APOTHEM - S.FLAT) / math.cos(math.radians(30))
        c = [(r * math.cos(math.radians(30 + 60 * k)), r * math.sin(math.radians(30 + 60 * k))) for k in range(6)]
        return [(a[0] + (b[0] - a[0]) * t / n, a[1] + (b[1] - a[1]) * t / n)
                for a, b in zip(c, c[1:] + c[:1]) for t in range(n)]

    def lines_at(x, y):
        return S.contours(np.arctan2(y, x))

    def zone(x, y):
        d = hexgeo.dist_to_border(x, y)
        rim, change, _ = S.contours(np.float64(math.atan2(y, x)))
        if pools and float(S.pool_past(x, y)) < S.BED_PAST:
            return 3
        return 0 if d < rim else (1 if d < change else 2)

    def points(i, spacing):
        shore = []
        if pools:
            step, levels, pasts = SHORE[i]
            shore = [p for lv in levels for p in shore_ring(lv, None, step)] \
                + [p for q in pasts for p in shore_ring(0.0, q, step)]
        # A point on each crown, so a mound keeps its height in every LOD.
        tops = [(cx, cy) for cx, cy, *_ in S.MOUNDS[piece]
                if hexgeo.dist_to_border(cx, cy) > 4.6 and (not pools or float(S.pool_past(cx, cy)) > 1.2)]
        if not spacing:
            deep = [(px, -pz) for px, pz, r in S.POOLS if r > 1.8] if pools else \
                [(hx, hy) for hx, hy, *_ in S.HOLLOWS[piece]]
            return shore + tops + deep
        level = hexgeo.APOTHEM - S.FLAT
        near = np.array(shore + tops)
        clear = 0.42 * spacing
        pts = []
        for x, y in hexgeo.lattice_points(spacing, spacing * 0.5):
            d = hexgeo.dist_to_border(x, y)
            gap = min(abs(d - float(c)) for c in S.contours(np.float64(math.atan2(y, x))))
            gap = min(gap, abs(hexgeo.APOTHEM - d - level), float(np.hypot(near[:, 0] - x, near[:, 1] - y).min()))
            if gap > clear:
                pts.append((x, y))
        return shore + tops + pts

    root = scene.empty(piece)
    slot_mats = [materials.pbr_material("swamp_rim", materials.srgb("#4f7d32"), 0.9),
                 materials.pbr_material("swamp_edge", materials.srgb("#3b4422"), 0.9),
                 materials.pbr_material("swamp_peat", materials.srgb("#2e261f"), 0.7)]
    if pools:
        slot_mats.append(materials.pbr_material("swamp_bed", materials.srgb("#1f1815"), 0.5))
    skirt_mat = materials.pbr_material("swamp_skirt", materials.srgb("#6b4a2f"), 0.95)
    ring = hexgeo.border_ring(hexgeo.BORDER_SUBDIV)
    lods, zone_faces = [], []
    for i, (spacing, cstep, rows) in enumerate(zip(SPACING[piece], CONTOUR_STEP, SKIRT_ROWS)):
        lines = [p for which in range(3 if spacing else 2) for p in contour(which, cstep)]
        lines += level_ring((12, 7, 5)[i])
        cap = geom.cdt_cap(f"{piece}_lod{i}_cap", ring, points(i, spacing) + lines, relief)
        geom.set_cap_normals(cap, lambda x, y: S.slope(piece, x, y))
        uv.planar_cap_uv(cap)
        for m in slot_mats:
            cap.data.materials.append(m)
        counts = [0] * len(slot_mats)
        for p in cap.data.polygons:
            # A face with a corner on the border is always rim: the seam joint contract.
            at_border = any(hexgeo.dist_to_border(*cap.data.vertices[v].co.xy) < 1e-4 for v in p.vertices)
            p.material_index = 0 if at_border else zone(p.center.x, p.center.y)
            counts[p.material_index] += 1
        zone_faces.append(counts)
        sk = geom.skirt(f"{piece}_lod{i}_skirt", ring, hexgeo.LEVEL_STEP, rows)
        sk.data.uv_layers.new(name="UVMap")
        for d in sk.data.uv_layers["UVMap"].data:
            d.uv = (0.005, 0.005)
        sk.data.materials.append(skirt_mat)
        body = geom.join([cap, sk], f"{piece}_lod{i}")
        lod.triangulate(body)
        body.parent = root
        lods.append(body)
    lod.assert_border_identical(lods)
    tris = [geom.tri_count(o) for o in lods]
    cap_z = [v.co.z for v in lods[0].data.vertices if v.co.z > -0.9]
    flat = max(abs(v.co.z) for o in lods for v in o.data.vertices
               if v.co.z > -0.5 and hexgeo.dist_to_border(*v.co.xy) < S.FLAT)
    print(f"{piece}: tris per LOD {tris}, faces rim/edge/peat/bed {zone_faces}, top {max(cap_z):.3f} m, "
          f"lowest {min(cap_z):.3f} m, outer band {flat:.5f}, {facts}")
    budgets.check(tris, "base", piece)
    assert max(cap_z) < 0.6 and flat == 0.0, (max(cap_z), flat)

    collider.collider_from(lods[2], "hull", f"{piece}_collider").parent = root
    # Six prop anchors, as meadow_base: alternating inner and outer rings, on the surface, off the water.
    for n in range(6):
        a = math.radians(60 * n + 30 + random.uniform(-10.0, 10.0))
        r = (5.5 if n % 2 else 8.5) + random.uniform(-0.75, 0.75)
        while pools and float(S.pool_past(r * math.cos(a), r * math.sin(a))) < 0.5:
            a += math.radians(4.0)
        x, y = r * math.cos(a), r * math.sin(a)
        export.add_socket(f"anchor-prop-{n}", (x, y, relief(x, y)), root, kind="prop", radius=2.0)

    ao_stats = None
    if not skip_bake:
        bake.setup_cycles(samples=64)
        ao = bake.new_image(f"{piece}.ao", MASK_SIZE, non_color=True)
        bake.bake_to(lods[0], "AO", ao, margin=12)
        ao_png = bake.save_png(ao, str(out / f"{piece}.ao.tmp.png"))
        # Texel centres in Blender pixel order (row 0 = V 0): x = 32U - 16, y = 32V - 16.
        c = (np.arange(MASK_SIZE, dtype=np.float64) + 0.5) / MASK_SIZE * 2 * hexgeo.HEX_R - hexgeo.HEX_R
        xs, ys = (v.ravel() for v in np.meshgrid(c, c))
        dist = S.border_distance(xs, ys)
        phi_lines = lines_at(xs, ys)
        snow, wet = S.masks_field(dist, phi_lines)
        # On the rim, meadow_base's masks exactly (porosity 0.7 - 0.2 swell).
        s = S.field(dist, *phi_lines)[3]
        wet = wet + (0.7 - 0.2 * _terrain.undulation(xs, ys, np) - 0.6) * (1.0 - s)
        if pools:
            # No snow under the water, and the bed, always wet, takes nothing from the rain.
            dry = S.smooth(-0.04, 0.16, S.pool_past(xs, ys))
            snow, wet = snow * dry, S.WET_BED + (wet - S.WET_BED) * dry
        png = bake.make_masks(MASK_SIZE, snow.astype(np.float32), wet.astype(np.float32), 0.0, ao_png,
                              str(out / f"{piece}.masks.png"))
        os.remove(ao_png)
        _, px = bake.load_png(png)
        inside = dist > 0.5
        a = px[inside, 3]
        ao_stats = {"texels": int(inside.sum()), "min": float(a.min()), "mean": float(a.mean()),
                    "p01": float(np.percentile(a, 1)), "snowMin": float(px[inside, 0].min()),
                    "wetMin": float(px[inside, 1].min()), "wetMax": float(px[inside, 1].max())}
        print(f"{piece}: masks over the hex footprint {ao_stats}")
    export.export_glb(root, str(out / f"{piece}.glb"))
    ground = {"swamp_edge": lambda x, y: S.rim_color(x, y, lines_at(x, y))}
    for slot in ("swamp_peat",) + (("swamp_bed",) if pools else ()):
        ground[slot] = lambda x, y: S.ground_color(piece, x, y, lines_at(x, y))
    D.add_color0(out / f"{piece}.glb", ground)
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    extra = {}
    if pools:
        extra["pools"] = [{"centreRuntimeXZ": [px, pz], "radiusM": r, "depthM": S.depth_of(r),
                           "waterlineM": S.WATERLINE} for px, pz, r in S.POOLS]
        extra["poolFacts"] = facts
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                           channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE), maskStats=ao_stats,
                           capFacesPerSlot=zone_faces, moundTopM=round(max(cap_z), 4), skipped=skip_bake, **extra)
