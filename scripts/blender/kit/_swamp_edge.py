"""The swamp_swamp_edge family: open peat and moss over a swamp base's grass rim where two swamp tiles of
either kind touch, as `_tundra_ground.build_edge` does for the tundra. Both bases are level and alike under
it (`_swamp_ground`), so one overlay fits every edge of either, with a variant per open corner."""
import numpy as np

import _desert_ground as D
import _swamp_ground as S
from lib import bake, collider, export, geom, materials, scene, uv

A, border_distance = S.A, S.border_distance
EDGE = "swamp_swamp_edge"
MASK_SIZE = 256
FLAT_END = D.D_END - D.DIVE_RUN
ROWS = (((0.22, 0.45, 0.7, 0.95, 1.2, 1.5, 1.8, 2.1, 2.4, 2.7, FLAT_END, D.D_END), 26),
        ((0.6, 1.2, 1.8, 2.4, FLAT_END, D.D_END), 13), ((1.3, FLAT_END, D.D_END), 7))


def build(piece, prev_same, next_same, generator, out):
    """`swamp_swamp_edge` (both corners go on) or a `_t<prev><next>` variant of it."""
    scene.reset_scene(piece)
    root = scene.empty(piece)
    tapered = not (prev_same and next_same)
    mats = [materials.pbr_material(f"{EDGE}_peat", materials.srgb("#2e261f"), 0.7)]
    if tapered:
        mats.append(materials.pbr_material(f"{EDGE}_grass", materials.srgb("#4f7d32"), 0.9))

    def lines_at(x, y):
        return D.taper_contours(x, y, prev_same, next_same)

    lods, counts = [], []
    y_half = A * D.TAN30
    for i, (rows, cols) in enumerate(ROWS):
        o = D.overlay_lod(f"{piece}_lod{i}", rows, cols, prev_same, next_same)
        for m in mats:
            o.data.materials.append(m)
        n = [0, 0]
        for p in o.data.polygons:
            x, y = np.array([p.center.x]), np.array([p.center.y])
            p.material_index = int(tapered and border_distance(x, y)[0] < lines_at(x, y)[1][0])
            n[p.material_index] += 1
        counts.append(n)
        layer = o.data.uv_layers.new(name="UVMap")
        for loop in o.data.loops:
            co = o.data.vertices[loop.vertex_index].co
            layer.data[loop.index].uv = ((co.y + y_half) / (2 * y_half), (co.x - (A - D.D_END)) / D.D_END)
        o.parent = root
        lods.append(o)
    tris = [geom.tri_count(o) for o in lods]
    print(f"{piece}: tris per LOD {tris}, faces peat/grass {counts}")
    assert tris[1] <= 0.5 * tris[0] and tris[2] <= 0.15 * tris[0], tris
    assert not tapered or all(c[1] > 0 for c in counts), counts
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    export.add_socket("socket-lane-0", (A, 0.0, 0.0), root, kind="marsh", edge=0, offset=0.0)

    c = (np.arange(MASK_SIZE) + 0.5) / MASK_SIZE
    us, vs = np.meshgrid(c, c)
    xs, ys = (A - D.D_END + vs * D.D_END).ravel(), ((us * 2 - 1) * y_half).ravel()
    snow, wet = S.masks_field(border_distance(xs, ys), lines_at(xs, ys))
    bake.make_masks(MASK_SIZE, snow.astype(np.float32), wet.astype(np.float32), 0.0, None,
                    str(out / f"{piece}.masks.png"))
    glb = out / f"{piece}.glb"
    export.export_glb(root, str(glb))
    D.add_color0(glb, {f"{EDGE}_peat": lambda x, y: S.ground_color("swamp_base", x, y, lines_at(x, y))}
                 | ({f"{EDGE}_grass": lambda x, y: S.rim_color(x, y, lines_at(x, y))} if tapered else {}))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                           device="none", samples=0, marginPx=0,
                           channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE),
                           facesPerSlot=counts, epsM=D.EPS, depthM=D.D_END, skipped=True,
                           reason="analytic masks: a flat overlay has no occlusion to bake")
