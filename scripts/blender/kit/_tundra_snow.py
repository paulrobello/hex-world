"""Old snow for the tundra (refs tundra/ref-1, ref-2; owner BQ4 O1: it lies all year): thin patches with soft
melted edges, runtime scatter in tundra_base's level hollows. Never baked into the base: snow is the
strongest mark on the ground, and one baked layout would stamp the same shapes on every tile.

The piece is a round, slightly domed sheet of the `moss` set, no texture of its own. COLOR_0's A runs from 0 at
its middle to 1 at its rim, and the kit shader (`kit_common.wesl` `old_snow`, manifest slot `oldSnow`) draws
snow on it up to a line broken by world-space noise, so every patch melts to an outline of its own; past the
line the sheet shows the moss around it. As winter snow covers the ground the whole sheet turns to moss under
the same cover, so no outline shows through."""
import math

import bpy
import numpy as np

from lib import bake, budgets, collider, export, geom, materials, scene, uv

import _desert_ground as D
import _tundra_ground as T

MASK_SIZE = 64
WET_SNOW = 0.05  # snow does not darken in rain
DIP = 0.03
# Rings as a share of the reach, per LOD.
RINGS = ((0.35, 0.55, 0.70, 0.82, 0.92, 1.0), (0.55, 0.80, 1.0), (0.70, 1.0))


def build(piece, reach, thickness, segments, generator, out):
    """`reach`: the sheet's radius (m); `segments`: points a ring, per LOD."""
    scene.reset_scene(piece)
    T.check_means()
    root = scene.empty(piece)
    mat = materials.pbr_material(piece, materials.srgb("#eef0f3"), 0.6)
    lods = []
    for i, (n, rings) in enumerate(zip(segments, RINGS)):
        verts, faces = [(0.0, 0.0, thickness)], []
        for t in rings:
            z = -DIP if t == 1.0 else thickness * (1.0 - t ** 4)
            verts += [(reach * t * math.cos(2 * math.pi * j / n), reach * t * math.sin(2 * math.pi * j / n), z)
                      for j in range(n)]
        for j in range(n):
            m = (j + 1) % n
            faces.append((0, 1 + j, 1 + m))
            for k in range(len(rings) - 1):
                a, b = 1 + k * n, 1 + (k + 1) * n
                faces += [(a + j, b + j, b + m), (a + j, b + m, a + m)]
        mesh = bpy.data.meshes.new(f"{piece}_lod{i}")
        mesh.from_pydata(verts, [], faces)
        mesh.update()
        for p in mesh.polygons:
            p.use_smooth = True
            assert p.normal.z > 0.0, (piece, i, p.index)
        mesh.normals_split_custom_set_from_vertices([(0.0, 0.0, 1.0)] * len(verts))
        o = scene.link(bpy.data.objects.new(f"{piece}_lod{i}", mesh))
        o.data.materials.append(mat)
        layer = o.data.uv_layers.new(name="UVMap")
        for loop in o.data.loops:
            co = o.data.vertices[loop.vertex_index].co
            layer.data[loop.index].uv = (0.5 + co.x / (2.2 * reach), 0.5 + co.y / (2.2 * reach))
        o.parent = root
        lods.append(o)
    tris = [geom.tri_count(o) for o in lods]
    print(f"{piece}: tris per LOD {tris}")
    budgets.check(tris, "prop", piece)
    collider.collider_from(lods[2], "hull", f"{piece}_collider").parent = root

    def color(x, y):
        a = np.clip((np.hypot(x, y) / reach) ** 2, 0.0, 1.0)
        return np.stack([np.ones_like(a)] * 3 + [a], 1)

    c = ((np.arange(MASK_SIZE) + 0.5) / MASK_SIZE - 0.5) * 2.2
    us, vs = np.meshgrid(c, c)
    wet = WET_SNOW + (T.WET_MOSS - WET_SNOW) * D.smooth(0.65, 0.95, np.hypot(us.ravel(), vs.ravel()))
    bake.make_masks(MASK_SIZE, 1.0, wet.astype(np.float32), 0.0, None, str(out / f"{piece}.masks.png"))
    export.export_glb(root, str(out / f"{piece}.glb"))
    D.add_color0(out / f"{piece}.glb", {piece: color})
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                           device="none", samples=0, marginPx=0,
                           channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE),
                           reachM=reach, thicknessM=thickness, skipped=True,
                           reason="analytic masks: a flat patch has no occlusion to bake")
