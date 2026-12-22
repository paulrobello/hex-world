"""factory_yard: the P6 factory tile's walled sett yard (refs assets-source/refs/factory, owner PQ14
O1: ref-1 for the tile, ref-2 for the brick detail). Scripted route; shared code in _factory.py.

Layout (piece frame = tile frame moved to YARD_AT, yaw 0): a level yard of grey granite setts 7.6 m
(x) by 4.5 m (y) east of the works' east gable, whose cart doors open onto it; a low red-brick wall
with stone coping and piers on its south (road), east and north sides, an iron double gate standing open
in the south wall facing the road verge, the west side closed by the works' gable. The works' chimney
stack (factory_works, owner 2026-12-21: "The chimney should be coming out of the factory") stands on
the yard's north-west corner, engaged at the back of the gable, so the north wall runs into the stack
without an end pier and the stack's base course stands on the setts.

Materials: the walls sample the world-space `brick` set untinted; setts sample `gravel` tinted granite
grey; coping `plaster` tinted stone; iron is colour-only. One 1024² masks map (R snow, G porosity, A AO;
no night emitter).

Kind `prop` (LOD0 <= 1,500 tris), KTX2 class `piece`. The collider is the yard's box (setts and walls
to the wall top), so grass and scatter keep off the yard; the walker's parts are the wall runs and
their piers (data/pieces.ron `declared_parts`), it walks the setts through the gate and stands on their
top (data/pieces.ron `walk_floors`)."""
import math
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

from mathutils import Vector

from lib import bake, budgets, export, uv

import _factory as f
from _factory import DROP, Z

P = "factory_yard"
MASK_SIZE = 1024
AO_DIST = 0.8
UV_MARGIN = 0.010
# Yard, piece frame (Blender x east, y north). The tile places the piece at runtime (5.9, -7.25),
# which puts the setts' west edge against the works' east gable (x 2.0 in the tile).
HX, HY = 3.8, 2.25
SETT_Z = 0.06
SETT_UNDER = 0.12
WALL_H, WALL_T = 1.35, 0.34
COPE_H, COPE_O = 0.1, 0.05
PIER_W, PIER_H = 0.5, 1.55
GATE_X = (-1.85, 0.75)  # gate opening in the south wall (x); the gate is 2.6 m wide
GATE_SWING = 75.0  # degrees each leaf stands open into the yard
# The works' stack in this frame and the x where the north wall's line ends inside it (the run's end
# and coping 3 cm inside the shaft's round face).
STACK = f.stack_in(f.YARD_AT)
NORTH_END = STACK[0] + 0.88

LOOKS = {
    "walls": ((0.32, 0.1, 0.057), 0.85, f.HOOK_BRICK),
    "stone": (tuple(c * f.PLASTER_LIN for c in f.STONE[0]), f.STONE[1], f.HOOK_STONE),
    "setts": ((0.3, 0.3, 0.31), 0.85, (1.0, 0.55, 0.0)),
    "iron": (*f.IRON, f.HOOK_IRON),
}
S = {k: f"{P}_{k}" for k in LOOKS}
LOD2_DROPS = {S["iron"]: "gate leaves of 0.03 m bars: under a pixel at 400 m (0.31 m)",
              S["stone"]: "coping 0.1 m and pier caps 0.12 m tall: under a pixel at 400 m (0.31 m)"}


def runs():
    """Wall runs as ((x0, y0), (x1, y1), end pier) along each side's outer line, the gate opening left
    out; the north run ends inside the works' stack, without a pier there."""
    gx0, gx1 = GATE_X
    w = -HX + PIER_W / 2  # the west piers end flush with the setts' west edge, at the works' gable
    se, ne = (HX, -HY), (HX, HY)
    assert math.hypot(NORTH_END - STACK[0], HY + WALL_T / 2 + COPE_O - STACK[1]) < 0.9, "the north run ends inside the stack"
    return [((w, -HY), (gx0, -HY), True), ((gx1, -HY), (HX, -HY), True), (se, ne, True), (ne, (NORTH_END, HY), False)]


def wall(m, a, b, detail, end_pier=True):
    """A run centred on the line a-b, WALL_T thick, from DROP to WALL_H, with a coping (LOD0/1) and
    piers at a, at b (end_pier) and every ~2.6 m between (LOD0; LOD1 keeps the end piers without their
    caps)."""
    a, b = Vector((*a, 0)), Vector((*b, 0))
    t = (b - a).normalized()
    n = Z.cross(t)
    ln = (b - a).length
    mid = (a + b) / 2
    m.box(mid + Z * (DROP + WALL_H) / 2, t, n, Z, (ln, WALL_T, WALL_H - DROP), S["walls"], drop=(-Z,))
    if detail < 2:
        m.box(mid + Z * (WALL_H + COPE_H / 2), t, n, Z, (ln + 0.02, WALL_T + 2 * COPE_O, COPE_H), S["stone"], drop=(-Z,))
    npiers = max(1, round(ln / 2.6)) if detail == 0 else 1
    for k in range(npiers + (1 if end_pier else 0)):
        if detail == 2:
            break
        c = a + t * ln * k / npiers
        m.box(c + Z * (DROP + PIER_H) / 2, t, n, Z, (PIER_W, PIER_W, PIER_H - DROP), S["walls"], drop=(-Z,))
        if detail == 0:
            m.box(c + Z * (PIER_H + 0.06), t, n, Z, (PIER_W + 0.1, PIER_W + 0.1, 0.12), S["stone"], drop=(-Z,))


def gate(m, detail):
    """Two iron leaves standing open, each swung GATE_SWING into the yard about its pier's hinge, so
    the walker and the eye read an open gateway: rails and bars at LOD0, a single dark panel each at
    LOD1, nothing at LOD2 (LOD2_DROPS)."""
    gx0, gx1 = GATE_X
    h0, h1 = 0.05, 1.45
    hinge_l, hinge_r = gx0 + PIER_W / 2, gx1 - PIER_W / 2
    leaf = (hinge_r - hinge_l) / 2 - 0.02
    if detail == 2:
        return
    for hx, sgn in ((hinge_l, 1.0), (hinge_r, -1.0)):
        a = math.radians(GATE_SWING)
        d = Vector((sgn * math.cos(a), math.sin(a), 0.0))  # along the leaf from its hinge, into the yard
        h = Vector((hx, -HY, 0.0))
        e = h + d * leaf
        n = Z.cross(d)
        if detail == 1:
            for side in (-1.0, 1.0):
                o = n * side * 0.01
                m.face([h + o + Z * h0, e + o + Z * h0, e + o + Z * h1, h + o + Z * h1], S["iron"], n * side)
            continue
        for z in (0.2, 1.3):
            m.prism(h + Z * z, e + Z * z, Z, 0.04, 0.06, S["iron"])
        nb = 5
        for k in range(nb + 1):
            c = h + d * leaf * k / nb
            top = h1 + 0.12 * math.sin(math.pi * k / nb)  # arched top line
            m.prism(c + Z * h0, c + Z * top, d, 0.03, 0.03, S["iron"], caps=(False, True))


def setts(m):
    """The level sett yard, edge faces down to DROP on every side (hidden under walls on three); its
    west edge runs SETT_UNDER under the works' gable wall, so no grass shows at the cart doors."""
    pts = [(-HX - SETT_UNDER, -HY), (HX, -HY), (HX, HY), (-HX - SETT_UNDER, HY)]
    m.face([(x, y, SETT_Z) for x, y in pts], S["setts"], Z)
    for i in range(4):
        (x0, y0), (x1, y1) = pts[i], pts[(i + 1) % 4]
        out = Vector((y1 - y0, -(x1 - x0), 0)).normalized()
        m.face([(x0, y0, DROP), (x1, y1, DROP), (x1, y1, SETT_Z), (x0, y0, SETT_Z)], S["setts"], out)


def build(lod, names, mats):
    m = f.Mesh(names)
    setts(m)
    for a, b, end in runs():
        wall(m, a, b, lod, end_pier=end)
    gate(m, lod)
    return m.obj(f"{P}_lod{lod}", mats)


def main():
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    f.scene.reset_scene(P)
    root = f.scene.empty(P)
    names, mats = f.make_materials(P, LOOKS)
    lods = [build(i, names, mats) for i in range(3)]
    tris = f.tris(lods)
    print(f"{P}: tris per LOD {tris} ratios {tris[1] / tris[0]:.3f} {tris[2] / tris[0]:.3f}")
    budgets.check(tris, "prop", P)
    present = [{n for n in names if any(p.material_index == names.index(n) for p in o.data.polygons)} for o in lods]
    assert present[1] == present[0], ("LOD1 drops a slot", present[0] - present[1])
    assert present[0] - present[2] == set(LOD2_DROPS), ("LOD2 drops", present[0] - present[2])
    uv.atlas_unwrap(lods, margin=UV_MARGIN)
    density = {o.name: uv.measure_texel_density(o, MASK_SIZE) for o in lods}
    print(f"{P}: masks density px/m {density}")
    signature = bake.receiver_signature(lods)
    hooks = [LOOKS[n[len(P) + 1:]][2] for n in names]
    stats = None
    if not skip_bake:
        stats = f.bake_masks(P, out, lods, lods, names, hooks, MASK_SIZE, AO_DIST)
    for o in lods:
        o.data.shade_flat()
        o.parent = root
    # The yard box from x = -HX (east of the works' collider, which ends 5 cm past its gable) to the
    # pier caps' outer faces.
    reach = PIER_W / 2 + 0.05
    col = f.box_collider(f"{P}_collider", (-HX, -HY - reach, DROP), (HX + reach, HY + reach, WALL_H + COPE_H))
    col.parent = root
    export.export_glb(root, str(out / f"{P}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, P, __file__)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=f.SAMPLES, marginPx=f.BAKE_MARGIN,
                           aoDistanceM=AO_DIST, channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=density[f"{P}_lod0"], masksDensityPxPerM=density,
                           uvMargin=UV_MARGIN, maskStats=stats, skipped=skip_bake, lod2Drops=LOD2_DROPS,
                           layout={"tileAt": list(f.YARD_AT), "halfSize": [HX, HY], "wallTop": WALL_H + COPE_H,
                                   "settTop": SETT_Z, "settWest": -HX - SETT_UNDER, "gateX": list(GATE_X),
                                   "northWallEnd": NORTH_END, "stackAt": list(STACK)})


main()
