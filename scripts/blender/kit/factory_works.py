"""factory_works: the P6 factory tile's Victorian red-brick works and its 25 m chimney stack (refs
assets-source/refs/factory, owner PQ14 O1: ref-1 for the tile, ref-2 for the brick, window and chimney
detail; "Chimney smoke is a runtime effect", so the flue is open and nothing is built for it). Scripted
route; shared code in _factory.py.

A two-storey brick block 10.8 m long (x) by 4.8 m deep (y), eaves at 6.2 m, under a four-bay sawtooth
roof of grey slate whose ridges run front to back, so the road front (Blender -y, runtime +z: the tile
places the works at yaw 0 north of the road) shows ref-1's row of gables. Each bay's east slope carries
a glazed rooflight. Tall round-headed iron-framed windows in brick arches with stone sills and
keystones on both storeys (ref-2), a pale stone plinth, a stone string course at the first floor that
stops either side of the cart doors' stone surround (owner 2026-12-21: it cut through the doors),
stone quoins and gable copings, iron downpipes between the bays, a small arched door on the front and
a pair of arched timber cart doors in the east gable wall, which opens onto the sett yard
(factory_yard).

The chimney (owner 2026-12-21: "The chimney should be coming out of the factory"; ref-1, ref-2): a
round tapering brick stack engaged at the back of the east gable, its axis on the gable line so half
its base course stands in the works and half on the yard's setts, rising past the roof to a
corbelled crown (corbel, brick drum, stone cap round an open flue, dark inside). A stone base course
and two dark iron bands (ref-2). The stack's lathe shares its ring vertices and shades smooth, with
sharp edges only on the steps; the walls are flat-shaded masonry.

Kind `prop` (a building, PRD §6; LOD0 <= 1,500 tris, LOD1 <= 50 %, LOD2 <= 15 %), KTX2 class `piece`:
one 1024² masks atlas, every LOD on its own islands (as _house.build_piece) but the stack's shaft,
whose analytic islands (LOD0's) every LOD shares in the atlas's left strip. Walls sample the
world-space `brick` set untinted (courses level on every wall); the shaft samples it on UV0 through
`tileUvScale` (_factory.py); stone and slate sample `plaster` tinted; glass, iron, timber and soot are
colour-only. LOD1 drops quoins, keystones, arch rings, glazing bars and rooflight bars; LOD2 is the
shell, the roof, flat glass, the doors and the stack without its bands. The collider is the box of the
building and the stack's base course; the walker's parts are the building and the stack
(data/pieces.ron `declared_parts`)."""
import math
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

from mathutils import Vector

from lib import bake, budgets, export, uv

import _factory as f
from _factory import DROP, X, Y, Z, Wall

P = "factory_works"
MASK_SIZE = 1024
AO_DIST = 0.6
UV_MARGIN = 0.010
# Footprint and roof.
HL, HD = 5.4, 2.4  # half length (x), half depth (y)
EAVE = 6.2
BAYS = 4
PITCH = math.radians(38.0)
BAY_W = 2 * HL / BAYS
RISE = BAY_W / 2 * math.tan(PITCH)
ROOF_T, ROOF_OVER = 0.12, 0.18  # slab thickness; overhang past the front and back walls
RL_S, RL_Y = (0.35, 0.7), (1.0, 1.2)  # rooflight: fractions up the slope; inset from front, back (m)
# The string course (0.18 m) runs between the lower windows' keystones (top 3.15) and the upper sills
# (bottom 3.63), and stops at the cart doors' stone surround (`string_cuts`).
PLINTH_TOP, STRING_Z, STRING_H = 0.42, 3.36, 0.18
# Windows (u along each wall's tangent, sill z, width, height).
WIN_W, WIN_H = 0.95, 2.0
LOW_SILL, UP_SILL = 0.95, 3.75
DOOR = (1.35, 1.1, 2.65)  # front door: u (bay 2's centre), width, height
CART = (-0.75, 2.4, 3.3, 0.12)  # east cart doors: u (= piece y), width, height, sill z
SURROUND_W = 0.16  # f.arched_door's stone ring width
ARCH_SEG0 = 6  # f.arched_door's ring segments at LOD0: the cuts follow its outer chords at every LOD
# The chimney stack: its axis in the piece frame, engaged at the back of the east gable (0.45 m past
# the gable, 0.45 m in from the back wall), so the gable's back corner and quoins sit inside it.
STACK = f.STACK_XY
SHAFT_TOP = 25.0
T = SHAFT_TOP
BASE_R, BASE_TOP = f.STACK_BASE_R, 0.5  # stone base course
SHAFT_V0 = 0.56  # the shaft's strip starts at the ledge over the base course


def shaft_r(z):
    """The brick shaft's radius at height z: a straight taper from 0.97 m over the base course to
    0.665 m under the upper band."""
    return 0.97 - (0.97 - 0.665) * (z - SHAFT_V0) / (22.0 - SHAFT_V0)


# Per LOD: (radius, z) rings bottom to top, the slot of each span between them, segments round. The
# iron bands (one over the base course, one under the crown, ref-1) are flush dark spans (relief under
# 3 cm reads as nothing at play distance); the crown keeps ref-2's corbel, brick drum and stone cap at
# LOD0 and LOD1; the flue closes in a dark cone. LOD2 keeps the crown's silhouette in one drum.
STACK_LODS = [
    ([(BASE_R, DROP), (BASE_R, BASE_TOP), (0.97, SHAFT_V0), (shaft_r(0.86), 0.86), (0.665, 22.0),
      (0.661, 22.3), (0.645, T - 1.9), (0.77, T - 1.82), (0.77, T - 0.42), (0.86, T - 0.36), (0.86, T), (0.6, T)],
     ["stone", "stone", "iron", "shaft", "iron", "shaft", "shaft", "shaft", "stone", "stone", "stone"], 12),
    ([(BASE_R, DROP), (BASE_R, BASE_TOP), (0.97, SHAFT_V0), (0.645, T - 1.9), (0.77, T - 1.82),
      (0.77, T - 0.42), (0.86, T - 0.36), (0.86, T), (0.6, T)],
     ["stone", "stone", "shaft", "shaft", "shaft", "stone", "stone", "stone"], 8),
    ([(BASE_R, DROP), (0.97, SHAFT_V0), (0.645, T - 1.9), (0.8, T - 1.85), (0.8, T), (0.6, T)],
     ["stone", "shaft", "shaft", "shaft", "stone"], 6),
]
FLUE_DROP = 1.2
BRICK_TILES_ROUND = 3  # whole 2 m tiles round the shaft (circumference 6.0 m: r 0.95 near the foot)
UV_PER_M = 1.0 / 32.0  # masks atlas units per metre on the shaft strip
STRIP_U = 0.21  # the shaft strip's width in the atlas (left)

LOOKS = {
    "walls": ((0.32, 0.1, 0.057), 0.85, f.HOOK_BRICK),
    "shaft": ((0.32, 0.1, 0.057), 0.85, f.HOOK_BRICK),
    "stone": (tuple(c * f.PLASTER_LIN for c in f.STONE[0]), f.STONE[1], f.HOOK_STONE),
    "slate": (tuple(c * f.PLASTER_LIN for c in f.SLATE[0]), f.SLATE[1], (1.0, 0.3, 0.0)),
    "glass": (*f.GLASS, f.HOOK_GLASS),
    "iron": (*f.IRON, f.HOOK_IRON),
    "timber": ((0.16, 0.1, 0.055), 0.75, (1.0, 0.5, 0.0)),
    "soot": ((0.02, 0.018, 0.017), 0.95, (0.3, 0.6, 0.0)),
}
S = {k: f"{P}_{k}" for k in LOOKS}
S["brick"] = S["walls"]  # arch rings are wall brick
LOD2_DROPS = {S["iron"]: "downpipes 0.10 m, glazing bars 0.05 m wide and the stack's 0.3 m bands: under a pixel at 400 m (0.31 m)"}


def stack_reach(z):
    """The stack's radius at height z on LOD0 (the base course below BASE_TOP)."""
    return BASE_R if z <= BASE_TOP else shaft_r(z)


def at_stack_x(y, z):
    """x of the stack's west face on the line y (where a band or wall along x meets it)."""
    r = stack_reach(z)
    return STACK[0] - math.sqrt(r * r - (y - STACK[1]) ** 2)


def at_stack_y(x, z):
    """y of the stack's south face on the line x (where a band along the east gable meets it)."""
    r = stack_reach(z)
    return STACK[1] - math.sqrt(r * r - (x - STACK[0]) ** 2)


def arch_half(dz):
    """Half width of the cart doors' surround (its LOD0 outer chords) at dz over the springing, or
    0 above its crown."""
    r = CART[1] / 2 + SURROUND_W
    pts = [(r * math.cos(math.pi * k / ARCH_SEG0), r * math.sin(math.pi * k / ARCH_SEG0)) for k in range(ARCH_SEG0 // 2 + 1)]
    if dz <= 0:
        return r
    for (u0, v0), (u1, v1) in zip(pts, pts[1:]):
        if v0 <= dz <= v1:
            return u0 + (u1 - u0) * (dz - v0) / (v1 - v0)
    return 0.0


def string_cuts():
    """The string course's two ends at the cart doors: u at the band's bottom and top on each side, on
    the surround's outer chords, so the band butts into the arch dressing."""
    zs = CART[3] + CART[2] - CART[1] / 2
    z0, z1 = STRING_Z - STRING_H / 2, STRING_Z + STRING_H / 2
    hb, ht = arch_half(z0 - zs), arch_half(z1 - zs)
    assert hb > 0.2, "the band must meet the surround's flank, not pass over its crown"
    return (CART[0] - hb, CART[0] - ht), (CART[0] + hb, CART[0] + ht)


def band(m, a, b, n, z0, z1, pr, ends=(True, True), bottom=True, slant=((0.0, 0.0), (0.0, 0.0))):
    """A stone band on a wall: from a to b (points on the wall face, xy), proud pr along the outward
    normal n, from z0 to z1. Each end is a face (ends) and may slant: slant[i] = (offset at the bottom,
    at the top) along a -> b, so a band can butt into a round arch. No face against the wall."""
    a, b, n = Vector((*a, 0)), Vector((*b, 0)), Vector((*n, 0))
    t = (b - a).normalized()
    pa = [a + t * slant[0][0], a + t * slant[0][1]]
    pb = [b + t * slant[1][0], b + t * slant[1][1]]
    zz = (z0, z1)
    P = lambda p, k, o: Vector((p.x, p.y, zz[k])) + n * o  # noqa: E731
    m.face([P(pa[0], 0, pr), P(pb[0], 0, pr), P(pb[1], 1, pr), P(pa[1], 1, pr)], S["stone"], n)
    m.face([P(pa[1], 1, 0), P(pb[1], 1, 0), P(pb[1], 1, pr), P(pa[1], 1, pr)], S["stone"], Z)
    if bottom:
        m.face([P(pa[0], 0, 0), P(pb[0], 0, 0), P(pb[0], 0, pr), P(pa[0], 0, pr)], S["stone"], -Z)
    for keep, p, d in ((ends[0], pa, -t), (ends[1], pb, t)):
        if keep:
            m.face([P(p[0], 0, 0), P(p[0], 0, pr), P(p[1], 1, pr), P(p[1], 1, 0)], S["stone"], d)


def bay_x(i):
    """Bay i's west edge, ridge and east edge x."""
    x0 = -HL + i * BAY_W
    return x0, x0 + BAY_W / 2, x0 + BAY_W


def end_wall_outline():
    """(x, z) outline of a front or back wall: the foot, then the sawtooth top west to east."""
    pts = [(-HL, DROP), (HL, DROP)]
    for i in reversed(range(BAYS)):
        x0, xm, x1 = bay_x(i)
        pts += [(x1, EAVE), (xm, EAVE + RISE - 0.04)]
    pts.append((-HL, EAVE))
    return pts


def shell(m, detail):
    for y, ny in ((-HD, -1.0), (HD, 1.0)):
        m.face([(x, y, z) for x, z in end_wall_outline()], S["walls"], (0, ny, 0))
    for x, nx in ((HL, 1.0), (-HL, -1.0)):
        m.face([(x, -HD, DROP), (x, HD, DROP), (x, HD, EAVE), (x, -HD, EAVE)], S["walls"], (nx, 0, 0))
    # Plinth and string course: proud stone bands round the walls. They stop at the stack (the back
    # wall's and the east gable's ends at its face) and at the cart doors' surround: the plinth either
    # side of the door opening, the string course against the arch's outer chords (string_cuts).
    lo, hi = string_cuts()
    for z0, z1, pr, on in ((DROP, PLINTH_TOP, 0.04, True), (STRING_Z - STRING_H / 2, STRING_Z + STRING_H / 2, 0.05, detail < 2)):
        if not on:
            continue
        bottom = z0 > DROP
        zm = (z0 + z1) / 2
        # Front (its ends wrap the corners), then the west gable between them.
        band(m, (-HL - pr, -HD), (HL + pr, -HD), (0, -1), z0, z1, pr, ends=(True, True), bottom=bottom)
        band(m, (-HL, HD), (-HL, -HD), (-1, 0), z0, z1, pr, ends=(False, False), bottom=bottom)
        # Back wall: from the west corner into the stack (its end hidden 2 cm inside the round face).
        xs = at_stack_x(HD + pr, zm) + 0.02
        band(m, (xs, HD), (-HL - pr, HD), (0, 1), z0, z1, pr, ends=(True, True), bottom=bottom)
        # East gable (u = y, from the front corner north): to the door, then on to the stack.
        ys = at_stack_y(HL, zm) + 0.02
        if z1 <= PLINTH_TOP + 1e-6:
            hw = CART[1] / 2 + SURROUND_W
            segs = (((-HD, CART[0] - hw), ((0, 0), (0, 0))), ((CART[0] + hw, ys), ((0, 0), (0, 0))))
        else:
            segs = (((-HD, lo[0]), ((0, 0), (0, lo[1] - lo[0]))), ((hi[0], ys), ((0, hi[1] - hi[0]), (0, 0))))
        for k, ((ua, ub), sl) in enumerate(segs):
            band(m, (HL, ua), (HL, ub), (1, 0), z0, z1, pr, ends=(k == 1, True), bottom=bottom, slant=sl)
    if detail == 0:
        # Quoins: alternately long on the long and the short face, 3 cm proud of both; the east gable's
        # back corner stands inside the stack and has none.
        for sx in (1, -1):
            for sy in (1, -1):
                if (sx, sy) == (1, 1):
                    continue
                for q in range(6):
                    a, b = (0.5, 0.28) if q % 2 == 0 else (0.28, 0.5)
                    zq = PLINTH_TOP + 0.2 + q * 0.95
                    if abs(zq - STRING_Z) < 0.3:
                        continue
                    c = (sx * (HL - a / 2 + 0.03), sy * (HD - b / 2 + 0.03), zq)
                    m.box(c, X, Y, Z, (a, b, 0.3), S["stone"], drop=(Vector((-sx, 0, 0)), Vector((0, -sy, 0))))


def roof(m, detail):
    """Per bay two slate slabs from the eave to the ridge, front to back with ROOF_OVER past the walls,
    stone copings up both gable verges (LOD0, LOD1) and a glazed rooflight on the east slope."""
    y0, y1 = -HD - ROOF_OVER, HD + ROOF_OVER
    for i in range(BAYS):
        x0, xm, x1 = bay_x(i)
        ridge = Vector((xm, 0, EAVE + RISE))
        for xe, sgn in ((x0, -1.0), (x1, 1.0)):
            eave = Vector((xe, 0, EAVE))
            n = Vector((sgn * math.sin(PITCH), 0, math.cos(PITCH)))
            top = [Vector((eave.x, y, eave.z)) for y in (y0, y1)] + [Vector((ridge.x, y, ridge.z)) for y in (y1, y0)]
            m.face(top, S["slate"], n)
            if detail < 2:
                # Slab edges: eave fascia, verges at both ends, the underside over the gable overhangs.
                dn = -n * ROOF_T
                for a, b in ((top[0], top[1]),):
                    m.face([a, b, b + dn, a + dn], S["slate"], Vector((sgn, 0, -0.2)))
                for k, ny in ((0, -1.0), (2, 1.0)):
                    a, b = (top[0], top[3]) if ny < 0 else (top[1], top[2])
                    m.face([a, b, b + dn, a + dn], S["slate"], Vector((0, ny, 0)))
            if sgn > 0:
                # Rooflight on the east slope (ref-1: a glazed strip on a mostly slate slope): RL_S up
                # the slope, RL_Y along it from the front, glazing bars every ~0.55 m at LOD0.
                up = (ridge - eave).normalized()
                ln = (ridge - eave).length
                (s0, s1), (ya, yb) = RL_S, (y0 + RL_Y[0], y1 - RL_Y[1])
                g = [eave + up * ln * s + Y * y + n * 0.02 for s, y in ((s0, ya), (s0, yb), (s1, yb), (s1, ya))]
                m.face(g, S["glass"], n)
                if detail == 0:
                    nbar = round((yb - ya) / 0.55)
                    for k in range(1, nbar):
                        y = ya + (yb - ya) * k / nbar
                        a = eave + up * ln * s0 + Y * y + n * 0.035
                        b = eave + up * ln * s1 + Y * y + n * 0.035
                        side = Y * 0.025
                        m.face([a - side, a + side, b + side, b - side], S["iron"], n)
        if detail < 2:
            # Copings: stone bars up both verges of each gable, front and back.
            for yy in (-HD - 0.02, HD + 0.02):
                for xe in (x0, x1):
                    a = Vector((xe, yy, EAVE + 0.06))
                    b = Vector((xm, yy, EAVE + RISE + 0.06))
                    m.prism(a, b, Z, 0.4, 0.14, S["stone"], caps=(False, xe == x0))


def openings(m, detail):
    s = S
    walls = {"front": Wall((0, -1, 0), (0, -HD, 0)), "back": Wall((0, 1, 0), (0, HD, 0)),
             "east": Wall((1, 0, 0), (HL, 0, 0)), "west": Wall((-1, 0, 0), (-HL, 0, 0))}
    # One window per bay per storey on the road front (bay centres), the door in place of bay 2's
    # lower window.
    us = [bay_x(i)[1] for i in range(BAYS)]
    for u in us:
        f.arched_window(m, walls["front"], u, UP_SILL, WIN_W, WIN_H, s, detail)
        if abs(u - DOOR[0]) > 0.1:
            f.arched_window(m, walls["front"], u, LOW_SILL, WIN_W, WIN_H, s, detail)
    f.arched_door(m, walls["front"], DOOR[0], DOOR[1], DOOR[2], s, detail, z0=PLINTH_TOP)
    f.arched_window(m, walls["west"], 0.0, LOW_SILL, WIN_W, WIN_H, s, detail)
    f.arched_window(m, walls["west"], 0.0, UP_SILL, WIN_W, WIN_H, s, detail)
    # The back wall's frame (Wall t) runs toward -x; its windows sit at the bay centres, upper storey
    # (the east bay's ring ends 0.3 m short of the stack).
    for u in us:
        f.arched_window(m, walls["back"], u, UP_SILL, WIN_W, WIN_H, s, detail)
    f.arched_window(m, walls["east"], CART[0], UP_SILL, WIN_W, WIN_H, s, detail)
    f.arched_door(m, walls["east"], CART[0], CART[1], CART[2], s, detail, z0=CART[3])
    if detail < 2:
        # Iron downpipes between the bays on the front and back, from the valley gutters to the plinth.
        for y, ny in ((-HD, -1.0), (HD, 1.0)):
            for xv in (bay_x(i)[2] for i in range(BAYS - 1)):
                c = Vector((xv, y + ny * 0.07, 0))
                m.prism(c + Z * PLINTH_TOP, c + Z * (EAVE + 0.05), Vector((0, ny, 0)), 0.1, 0.1, S["iron"], caps=(False, True), drop_down=True)


def stack(m, lod):
    rings, spans, seg = STACK_LODS[lod]
    f.lathe(m, STACK, rings, [S[s] for s in spans], seg, S["shaft"], BRICK_TILES_ROUND * f.TILE_M, UV_PER_M,
            SHAFT_V0, FLUE_DROP, S["soot"], hidden=lambda p: p.x < HL - 0.01 and p.y < HD - 0.01 and p.z < EAVE)


def build(lod, names, mats):
    """Two objects per LOD: the building (flat) and the stack's lathe (smooth)."""
    m = f.Mesh(names)
    shell(m, lod)
    roof(m, lod)
    openings(m, lod)
    body = m.obj(f"{P}_lod{lod}_body", mats)
    c = f.Mesh(names)
    stack(c, lod)
    return body, c.obj(f"{P}_lod{lod}_stack", mats, smooth_angle=50.0)


def main():
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    f.scene.reset_scene(P)
    root = f.scene.empty(P)
    names, mats = f.make_materials(P, LOOKS)
    built = [build(i, names, mats) for i in range(3)]
    bodies, stacks = [b for b, _ in built], [c for _, c in built]
    tris = [b + c for b, c in zip(f.tris(bodies), f.tris(stacks))]
    split = list(zip(f.tris(bodies), f.tris(stacks)))
    print(f"{P}: tris per LOD {tris} (body, stack) {split} ratios {tris[1] / tris[0]:.3f} {tris[2] / tris[0]:.3f}")
    budgets.check(tris, "prop", P)
    f.pack_strip(bodies, stacks, S["shaft"], STRIP_U, UV_MARGIN)
    span_v = (SHAFT_TOP - SHAFT_V0) * UV_PER_M
    span_u = BRICK_TILES_ROUND * f.TILE_M * UV_PER_M
    assert span_u + 0.016 <= STRIP_U and span_v + 0.016 <= 1.0, (span_u, span_v)
    tile_k = 1.0 / (UV_PER_M * f.TILE_M)
    print(f"{P}: shaft tileUvScale {tile_k}")
    parts = bodies + stacks
    signature = bake.receiver_signature(parts)
    hooks = [LOOKS[n[len(P) + 1:]][2] for n in names]
    stats = None
    if not skip_bake:
        # Receivers: each LOD's body on its own islands and LOD0's stack, whose shaft islands LOD1 and
        # LOD2 share (baking theirs would overwrite LOD0's); their bands, base and crown sit on islands
        # of their own, which fill_unbaked fills with the slot's hooks and median AO. Each LOD's stack
        # shades its own body, and LOD0's body its stack.
        occ = {b.name: [c] for b, c in zip(bodies, stacks)} | {stacks[0].name: [bodies[0]]}
        stats = f.bake_masks(P, out, bodies + stacks[:1], parts, names, hooks, MASK_SIZE, AO_DIST, occluders=occ)
    lods = []
    for i, (b, c) in enumerate(zip(bodies, stacks)):
        b.data.shade_flat()
        lods.append(f.geom.join([b, c], f"{P}_lod{i}"))
    present = [{n for n in names if any(p.material_index == names.index(n) for p in o.data.polygons)} for o in lods]
    assert present[1] == present[0], ("LOD1 drops a slot", present[0] - present[1])
    assert present[0] - present[2] == set(LOD2_DROPS), ("LOD2 drops", present[0] - present[2])
    density = {o.name: uv.measure_texel_density(o, MASK_SIZE) for o in lods}
    print(f"{P}: masks density px/m {density}")
    for o in lods:
        o.parent = root
    # The box of the building and the stack's base course (grass and scatter keep off it; the walker's
    # parts are in data/pieces.ron).
    r = BASE_R + 0.05
    col = f.box_collider(f"{P}_collider", (-HL - 0.05, -HD - 0.05, DROP),
                         (STACK[0] + r, max(HD + 0.05, STACK[1] + r), SHAFT_TOP))
    col.parent = root
    export.export_glb(root, str(out / f"{P}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, P, __file__)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=f.SAMPLES, marginPx=f.BAKE_MARGIN,
                           aoDistanceM=AO_DIST, channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=density[f"{P}_lod0"], masksDensityPxPerM=density,
                           uvMargin=UV_MARGIN, maskStats=stats, skipped=skip_bake, lod2Drops=LOD2_DROPS,
                           shaftTileUvScale=tile_k, shaftUvPerM=UV_PER_M,
                           layout={"tileAt": list(f.WORKS_AT), "halfSize": [HL, HD], "eave": EAVE,
                                   "ridge": EAVE + RISE, "cartDoorY": CART[0], "stringCourse": [STRING_Z, STRING_H],
                                   "stringCuts": [list(c) for c in string_cuts()], "chimneyAt": list(STACK),
                                   "chimneyTop": SHAFT_TOP, "baseRadius": BASE_R,
                                   "flueRadius": STACK_LODS[0][0][-1][0]})


main()
