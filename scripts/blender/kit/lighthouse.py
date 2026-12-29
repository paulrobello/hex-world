"""lighthouse: the P6 lighthouse's tower, gravel yard and yard wall, with the lamp head as the part
`lighthouse_lamp_lod<n>` that the runtime turns about the vertical lens axis and hangs its beam from
(`hex_render::lighthouse`). The keeper's cottage
is house_cottage_b, placed by the tile at this piece's x = COTTAGE_AT_X facing back along -x. Owner-
approved references: assets-source/refs/lighthouse (ref-1..3, owner 2026-10-20). Scripted route;
geometry and slots in _lighthouse.py.

Kind `prop` (the windmill's kind: a building with a turning part on a tile, PRD §6; LOD0 <= 1,500
tris counting the lamp, LOD1 <= 50 %, LOD2 <= 15 %), KTX2 class `piece`: one 1024² masks atlas, every
LOD on its own islands, AO and the hooks (R snow, G porosity, B night on the windows and the lens)
baked per part, the body and the lamp separately so no shadow turns with the lens. The collider is
the yard's box (the gravel and wall out to the cottage front), so grass and scatter keep off the yard;
the walker's obstacles are its declared parts (the tower and the wall runs, data/pieces.ron)."""
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import bmesh
import bpy
import numpy as np

from lib import bake, budgets, export, geom, materials, scene

import _house
import _lighthouse as lh
import _tower_wall as tw

P = lh.P
MASK_SIZE = 1024
SAMPLES = 64
AO_DIST = 0.8
UV_MARGIN = 0.008
BAKE_MARGIN = 4


def yard_collider(lods):
    """The yard box: LOD0's footprint below head height (the gravel, the wall and the tower foot), from
    DROP to the wall top."""
    pts = [v.co for v in lods[0].data.vertices if v.co.z <= lh.YARD_TOP + lh.WALL_H + 1e-4]
    xs, ys = [p.x for p in pts], [p.y for p in pts]
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    z0, z1 = lh.DROP, lh.YARD_TOP + lh.WALL_H
    for v in bm.verts:
        v.co.x = (min(xs) + max(xs)) / 2 + v.co.x * (max(xs) - min(xs))
        v.co.y = (min(ys) + max(ys)) / 2 + v.co.y * (max(ys) - min(ys))
        v.co.z = (z0 + z1) / 2 + v.co.z * (z1 - z0)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(f"{P}_collider")
    bm.to_mesh(mesh)
    bm.free()
    o = scene.link(bpy.data.objects.new(f"{P}_collider", mesh))
    o["collider"] = "box"
    return o


def main():
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(P)
    root = scene.empty(P)
    for s, (col, rough, _) in lh.SLOTS.items():
        materials.pbr_material(f"{P}_{s}", (*col, 1.0), rough)
    bodies = [lh.body(i) for i in range(3)]
    lamps = [lh.lamp(i) for i in range(3)]
    parts = bodies + lamps
    tris = [geom.tri_count(b) + geom.tri_count(r) for b, r in zip(bodies, lamps)]
    split = [(geom.tri_count(b), geom.tri_count(r)) for b, r in zip(bodies, lamps)]
    print(f"{P}: tris per LOD {tris} (body, lamp) {split} ratios {tris[1] / tris[0]:.3f} {tris[2] / tris[0]:.3f}")
    budgets.check(tris, "prop", P)
    # spin_lamps turns the node about its local +Y (Blender +Z, unrotated here): the lamp's vertices
    # centre on that axis, so it turns in place.
    for r in lamps:
        assert tuple(r.rotation_euler) == (0.0, 0.0, 0.0), f"{r.name} is rotated"
        co = np.array([v.co[:] for v in r.data.vertices])
        off = float(np.hypot(*co[:, :2].mean(axis=0)))
        assert off < 0.01, f"{r.name} off its vertical axis by {off:.4f} m"

    density = tw.layout([bodies[0], lamps[0]], bodies[1:] + lamps[1:], lh.PLACES, lh.RECTS, UV_MARGIN)
    print(f"{P}: masks density px/m {density}")
    signature = bake.receiver_signature(parts)
    stats = None
    if not skip_bake:
        bake.setup_cycles(samples=SAMPLES)
        scn = bpy.context.scene
        scn.world = scn.world or bpy.data.worlds.new(P)  # reset_scene leaves no world
        scn.world.light_settings.distance = AO_DIST
        ao = bake.new_image(f"{P}.ao", MASK_SIZE, non_color=True)
        baked = tw.bake_order(bodies, lamps)
        for i, o in enumerate(baked):
            bake.bake_to(o, "AO", ao, margin=BAKE_MARGIN, clear=i == 0)
        ao_png = bake.save_png(ao, str(out / f"{P}.ao.tmp.png"))
        mats = [bpy.data.materials[n] for n in lh.NAMES]
        keep = {m.name: tuple(m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value) for m in mats}
        for s, (_, _, hk) in lh.SLOTS.items():
            bpy.data.materials[f"{P}_{s}"].node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*hk, 1.0)
        hooks = bake.new_image(f"{P}.hooks", MASK_SIZE, non_color=True)
        for i, o in enumerate(baked):
            bake.bake_emit_input([], o, "Base Color", hooks, margin=BAKE_MARGIN, clear=i == 0)
        hooks_png = bake.save_png(hooks, str(out / f"{P}.hooks.tmp.png"))
        for m in mats:
            m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = keep[m.name]
        _, hk = bake.load_png(hooks_png)
        masks_png = bake.make_masks(MASK_SIZE, hk[:, 0], hk[:, 1], hk[:, 2], ao_png, str(out / f"{P}.masks.png"))
        os.remove(ao_png)
        os.remove(hooks_png)
        _, px = bake.load_png(masks_png)
        # Thin members (glazing bars, rails, finial) cover no texel centre: fill their slot's hooks and
        # AO (the house family's fill), then assert every LOD triangle samples a baked texel.
        px, filled = _house.fill_unbaked(px, parts, MASK_SIZE, [hk_ for _, _, hk_ in lh.SLOTS.values()])
        px, grime = lh.weather(px, MASK_SIZE)
        bake.write_png(MASK_SIZE, px, masks_png, non_color=True)
        _, px = bake.load_png(masks_png)
        covered = px[:, 1] > 0.01
        a = px[covered, 3]
        samples = _house.centroid_samples(parts, px, MASK_SIZE, lh.NAMES, P)
        stats = {"aoMean": float(a.mean()), "aoP05": float(np.percentile(a, 5)),
                 "nightTexels": int((px[:, 2] > 0.5).sum()), "coverage": float(covered.mean()),
                 "filledTexels": filled, "centroids": samples, "grimeMean": grime}
        print(f"{P}: masks {stats}")
        bad = {k: v["unbakedTris"] for k, v in samples.items() if v["unbakedTris"]}
        assert not bad, f"triangles on unbaked masks texels: {bad}"

    for o in parts:
        tw.stain(o, {f"{P}_white", f"{P}_red"}, lh.stain_colour)
        o.parent = root
    col = yard_collider(bodies)
    col.parent = root
    export.export_glb(root, str(out / f"{P}.glb"))
    tw.finish(out / f"{P}.glb")
    report = export.write_export_report(str(out / "export-report.json"), root, P, __file__)
    report["lodTris"] = {f"{P}_lod{i}": t for i, t in enumerate(tris)}
    report["partTris"] = {o.name: geom.tri_count(o) for o in parts}
    report["lamp"] = {"nodes": [o.name for o in lamps], "spinAxisLocal": [0.0, 1.0, 0.0],
                      "beamAxisLocal": [1.0, 0.0, 0.0], "lensCentreRuntime": [0.0, lh.LENS_Z, 0.0]}
    (out / "export-report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=SAMPLES, marginPx=BAKE_MARGIN,
                           aoDistanceM=AO_DIST, channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=density[f"{P}_lod0"], masksDensityPxPerM=density,
                           uvMargin=UV_MARGIN, maskStats=stats, skipped=skip_bake,
                           layout={"cottageAtX": lh.COTTAGE_AT_X, "cottagePiece": "house_cottage_b",
                                   "yardTop": lh.YARD_TOP, "wallTop": lh.YARD_TOP + lh.WALL_H,
                                   "towerRadiusAtGround": lh.radius(0.0) + 0.12, "galleryZ": lh.GAL_Z1,
                                   "domeTopZ": lh.EAVE_Z1 + lh.DOME_H, "finialTop": lh.FINIAL_TOP})


main()
