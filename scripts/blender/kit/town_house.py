"""town_house: the timber-framed house of the town street (pack `town`; approved refs
assets-source/refs/town_street, ref-1's left house and its back in the front row).

Cream render between dark timbers on a low brick plinth, the upper storey jettied 0.1 m over the ground
floor, two steep front gables with curved braces, one clay-tile roof, twin brick shafts set cornerwise on the
ridge and a third brick stack outside the +y gable, leaded casements, and a plank door on a stone step. The
back is plain render with one small window, a gutter and a downpipe (ref-1's front row).

The two front gables stand flush with the upper front wall, so the main roof's front slope starts on that
wall and has no eave of its own: each gable slope ends on the main slope's plane (`main_x`), and the two
gables meet in a valley over the downpipe. Frame, envelope and pipeline: _town_buildings.py."""
import math
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

from mathutils import Vector

import _town_buildings as t
from _town_buildings import BRACE, DROP, PLINTH_TOP, POST, RAIL, SLAB, STUD, X, Y, Z, Wall

P = "town_house"
HALF = 3.4
YL, YR = -3.22, 2.83  # side walls; the outside stack fills the frontage past YR
XB, JET, JZ = -5.35, 0.10, 2.52  # back wall, the upper front wall's jetty, the jetty's underside
VALLEY = (YL + YR) / 2
GH = (YR - YL) / 4  # half a gable's width
GABLES = (YL + GH, YR - GH)
SURF = 4.68  # height of both roofs' surfaces over the upper front wall line
GP, MP = math.tan(math.radians(56.0)), math.tan(math.radians(47.0))
XR = (JET + XB) / 2  # main ridge
RIDGE = SURF + (JET - XR) * MP
G_RIDGE = SURF + GH * GP
XF = 0.295  # the gables' verge; the bargeboards stand 5 cm proud of it
VERGE_L, VERGE_R = -3.37, 2.98
EAVE_OUT, BACK_OUT = 0.13, 0.27  # overhang of the gables' outer eaves and of the back eave
TUCK = 0.08  # how far a gable slope runs on under the main slope
HIDE = 0.1  # the main front slope starts this far behind the gable walls, under the gables' slopes
PLATE = 4.47  # tie beams across the gables
WALL_TOP = SURF - SLAB / 2

LOOKS = {
    "walls": ((1.0, 0.9, 0.66), 0.9, (1.0, 0.5, 0.0), "plaster"),
    "roof": ((0.22, 0.1, 0.062), 0.85, (1.0, 0.35, 0.0), "plaster"),
    "brick": ((1.0, 1.0, 1.0), 0.85, (1.0, 0.45, 0.0), "brick"),
    "stone": ((0.45, 0.42, 0.37), 0.9, (1.0, 0.4, 0.0), "plaster"),
    "timber": ((0.085, 0.055, 0.036), 0.8, (1.0, 0.6, 0.0), None),
    "frame": ((0.17, 0.095, 0.05), 0.72, (1.0, 0.5, 0.0), None),
    "glass": ((0.2, 0.16, 0.1), 0.2, (0.0, 0.05, 1.0), None),
    "iron": ((0.03, 0.03, 0.032), 0.5, (0.6, 0.15, 0.0), None),
    "pots": ((0.5, 0.19, 0.095), 0.85, (1.0, 0.35, 0.0), "plaster"),
}
LOD2_DROPS = {
    "frame": "casement frames 0.06 m and the door 0.9 m wide between posts: the frames are a fifth of a pixel at 400 m (0.31 m), and the door is drawn in timber",
    "iron": "gutter, downpipes and leads at most 0.1 m wide: a third of a pixel at 400 m (0.31 m)",
    "pots": "chimney pots 0.26 m across: under a pixel at 400 m (0.31 m)",
}
# Casements on the front: (upper storey, centre y, sill z, width, height, lights, panes across a light, down).
CASEMENTS = [(True, GABLES[0], 3.3, 1.14, 0.98, 3, 2, 3), (True, GABLES[1], 3.3, 1.14, 0.98, 3, 2, 3),
             (False, GABLES[0], 1.12, 1.14, 1.08, 3, 2, 3), (False, 1.83, 1.05, 1.3, 1.15, 4, 1, 2)]
DOOR = (0.42, 0.92, 0.35, 2.25)  # centre y, width, bottom, top


def main_x(z):
    """x of the main front slope's surface at height z."""
    return JET - (z - SURF) / MP


def roofs(m, s, lod):
    sw = t.Sweep((0, 0, 0), X, Y)
    n = 10 if lod == 0 else 0
    y0, y1 = (lambda z: VERGE_L), (lambda z: VERGE_R)
    verge = ((VERGE_L, YL), (YR, VERGE_R))
    ridge = (XR, RIDGE)
    t.slope(m, s["roof"], sw, (JET - HIDE, SURF + HIDE * MP), ridge, n, y0, y1, (True, True), None, verge)
    t.slope(m, s["roof"], sw, (XB - BACK_OUT, SURF - BACK_OUT * MP), ridge, n, y0, y1, (True, True),
            (XB, YL, YR), verge)
    if lod == 0:
        t.ridge_cap(m, s["roof"], sw, ridge, (MP, MP), VERGE_L, VERGE_R)
    for gy, outer in zip(GABLES, (-1, 1)):
        for side in (-1, 1):
            g = t.Sweep((0, gy, 0), Y * side, X)
            run = GH + (EAVE_OUT if side == outer else 0.0)
            t.slope(m, s["roof"], g, (run, G_RIDGE - run * GP), (0.0, G_RIDGE), 7 if lod == 0 else 0,
                    lambda z: min(main_x(z), JET) - TUCK - HIDE, lambda z: XF, (False, lod < 2), None, ((JET, XF),))
        if lod == 0:
            g = t.Sweep((0, gy, 0), Y, X)
            t.ridge_cap(m, s["roof"], g, (0.0, G_RIDGE), (GP, GP), main_x(G_RIDGE) - 0.05, XF + 0.02, (False, True), 0.11)
        # Bargeboards under the tile ends.
        w = Wall((1, 0, 0), (XF, 0, 0))
        for side in (-1, 1):
            run = GH + (EAVE_OUT - 0.05 if side == outer else 0.0)
            top0 = w.p(gy + side * run, G_RIDGE - run * GP - 0.02)
            top1 = w.p(gy, G_RIDGE - 0.02)
            drop = Z * (0.36 if lod < 2 else 0.4)  # 0.2 m square to the slope
            # Cut upright at the apex, so the two boards of a gable meet on one line.
            out = X * (0.05 if lod < 2 else 0.01)
            quad = [top0, top1, top1 - drop, top0 - drop]
            m.face([q + out for q in quad], s["timber"], X)
            if lod < 2:
                for i, j, d in ((0, 1, Y * side + Z), (3, 2, -Y * side - Z), (0, 3, Y * side)):
                    m.face([quad[i], quad[j], quad[j] + out, quad[i] + out], s["timber"], d)

def walls(m, s, lod):
    z0 = PLINTH_TOP if lod < 2 else DROP
    front = 0.0 if lod < 2 else JET
    if lod < 2:
        m.face([(0, YL, z0), (0, YR, z0), (0, YR, JZ), (0, YL, JZ)], s["walls"], X)
        m.face([(0, YL, JZ), (0, YR, JZ), (JET, YR, JZ), (JET, YL, JZ)], s["timber"], -Z)
    zb = JZ if lod < 2 else z0
    for gy in GABLES:
        a, b = gy - GH, gy + GH
        m.face([(JET, a, zb), (JET, b, zb), (JET, b, WALL_TOP), (JET, gy, G_RIDGE - 0.1), (JET, a, WALL_TOP)], s["walls"], X)
    m.face([(XB, YL, z0), (XB, YR, z0), (XB, YR, WALL_TOP), (XB, YL, WALL_TOP)], s["walls"], -X)
    for y, d in ((YL, -Y), (YR, Y)):
        outline = [(XB, y, z0), (front, y, z0)]
        if lod < 2:
            outline += [(front, y, JZ), (JET, y, JZ)]
        m.face([*outline, (JET, y, WALL_TOP), (XR, y, RIDGE - 0.08), (XB, y, WALL_TOP)], s["walls"], d)
    if lod < 2:
        y, w, *_ = DOOR
        t.plinth(m, YL, YR, XB, s["brick"], (y - w / 2 - 0.07, y + w / 2 + 0.07))
    # The threshold between the wall and the pavement, and the door's step.
    m.box(((0.03 + t.FRONT) / 2, (YL + YR) / 2, (DROP + t.THRESHOLD_TOP) / 2), X, Y, Z,
          (t.FRONT - 0.03, YR - YL + 0.1, t.THRESHOLD_TOP - DROP), s["stone"], drop=(-X, -Z))
    if lod < 2:
        y, w, z, _ = DOOR
        m.box((0.16, y, (t.THRESHOLD_TOP + z) / 2), X, Y, Z, (0.32, w + 0.3, z - t.THRESHOLD_TOP), s["stone"], drop=(-X, -Z))


def timbers(m, s, lod):
    """The frame on the front (ref-1) and a plainer one on the two gable ends; the back is bare render."""
    up, lo = Wall((1, 0, 0), (JET, 0, 0)), Wall((1, 0, 0), (0, 0, 0))
    tim = s["timber"]
    sides = lod == 0

    def bar(w, u0, z0, u1, z1, width, proud, minor=False):
        if lod == 0 or not minor:
            t.beam(m, w, u0, z0, u1, z1, width, proud, tim)

    if lod == 2:
        for w, z, h in ((up, JZ + 0.1, 0.3), (up, PLATE, 0.2)):
            t.flat(m, w, YL, z - h / 2, YR, z + h / 2, 0.02, tim)
        for y in (YL + 0.1, VALLEY, YR - 0.1):
            t.flat(m, up, y - 0.1, DROP, y + 0.1, PLATE, 0.015, tim)
        t.flat(m, up, DOOR[0] - DOOR[1] / 2, 0.2, DOOR[0] + DOOR[1] / 2, DOOR[3], 0.025, tim)
        return
    # Bressumer over the jetty, and tie beams.
    t.block(m, up, YL - 0.02, JZ - 0.02, YR + 0.02, JZ + 0.18, RAIL + 0.01, tim)
    bar(up, YL, PLATE, YR, PLATE, 0.17, RAIL)
    b0, p1 = JZ + 0.17, PLATE - 0.06
    for y in (YL + 0.09, YR - 0.09):
        bar(up, y, b0, y, p1, 0.18, POST)
    bar(up, VALLEY, b0, VALLEY, p1 + 0.2, 0.212, POST)  # wider than the 0.2 m rainwater head on it
    for gy, wa, wb in ((GABLES[0], YL + 0.18, VALLEY - 0.1), (GABLES[1], VALLEY + 0.1, YR - 0.18)):
        ww = CASEMENTS[0][3] / 2 + 0.11
        for sd, wall_u in ((-1, wa), (1, wb)):
            stud = gy + sd * ww
            bar(up, stud, b0, stud, p1, 0.12, STUD)
            # The large brace: out of the corner post under the tie, bending down along the window stud.
            foot = stud + sd * 0.1
            t.curve(m, up, (wall_u, p1 - 0.12), (foot, b0), (foot + sd * 0.04, p1 - 0.42), 0.14, BRACE, tim, 4 if lod == 0 else 2, sides)
            # The small brace in the gable, from the collar down to the king post's foot.
            t.curve(m, up, (gy + sd * 0.74, 5.4), (gy + sd * 0.24, PLATE + 0.07), (gy + sd * 0.3, 5.12), 0.12, BRACE, tim,
                    3 if lod == 0 else 2, sides)
        bar(up, gy, b0, gy, CASEMENTS[0][2] - 0.1, 0.12, STUD, True)
        bar(up, gy - 0.86, 5.46, gy + 0.86, 5.46, 0.14, RAIL)
        bar(up, gy, PLATE + 0.08, gy, G_RIDGE - 0.4, 0.15, POST)
    # Ground floor: sole plate, posts, window studs.
    sole, top = PLINTH_TOP + 0.07, JZ
    dy, dw, _, dt = DOOR
    bar(lo, YL, sole, dy - dw / 2 - 0.13, sole, 0.14, RAIL)
    bar(lo, dy + dw / 2 + 0.13, sole, YR, sole, 0.14, RAIL)
    for y, w in ((YL + 0.09, 0.18), (VALLEY, 0.18), (YR - 0.09, 0.18)):
        bar(lo, y, PLINTH_TOP, y, top, w, POST)
    for y in (dy - dw / 2 - 0.07, dy + dw / 2 + 0.07):
        bar(lo, y, t.THRESHOLD_TOP, y, top, 0.14, STUD + 0.014)
    bar(lo, dy - dw / 2, dt + 0.06, dy + dw / 2, dt + 0.06, 0.12, STUD)
    for _, cy, z, w, h, *_ in CASEMENTS[2:]:
        right = cy > 0
        for sd in (-1, 1):
            if right and sd < 0:
                continue
            bar(lo, cy + sd * (w / 2 + 0.11), sole, cy + sd * (w / 2 + 0.11), top, 0.12, STUD)
        a, b = (dy + dw / 2 + 0.13, cy + w / 2 + 0.11) if right else (cy - w / 2 - 0.11, cy + w / 2 + 0.11)
        bar(lo, a, z - 0.13, b, z - 0.13, 0.1, BRACE)
        if not right:
            bar(lo, cy, sole, cy, z - 0.13, 0.12, STUD - 0.002, True)
    # Joist ends under the jetty.
    if lod == 0:
        for k in range(4):
            y = YL + 0.6 + k * (YR - YL - 1.2) / 3
            t.block(m, lo, y - 0.055, JZ - 0.14, y + 0.055, JZ, 0.12, tim, drop=(Z,))
    # Gable ends: corner posts, a rail at the jetty, a tie, a king post (the stack stands before the right one's).
    for y, n in ((YL, -1), (YR, 1)):
        w = Wall((0, n, 0), (0, y, 0))

        def u(x, w=w):
            return w.t.x * x
        spans = ((XB, JET),) if n < 0 else ((XB, STACK_X - 0.42), (STACK_X + 0.42, JET))
        for a, b in spans:
            bar(w, u(a), PLATE, u(b), PLATE, 0.17, RAIL)
            bar(w, u(a), JZ + 0.08, u(b), JZ + 0.08, 0.18, RAIL)
        # The front corner's posts stand out to the face of the front wall's, on each storey.
        for x, za, zb in ((XB + 0.09, PLINTH_TOP, PLATE - 0.08), (POST - 0.092, PLINTH_TOP, JZ), (JET + POST - 0.092, JZ, PLATE + 0.05)):
            bar(w, u(x), za, u(x), zb, 0.18, POST)
        if n < 0:
            bar(w, u(XR), PLINTH_TOP, u(XR), PLATE, 0.16, POST)
            bar(w, u(XR), PLATE, u(XR), RIDGE - 0.35, 0.16, POST)
            bar(w, u(XR - 1.5), 5.85, u(XR + 1.5), 5.85, 0.14, RAIL, True)
        for sd in (-1, 1):
            corner = -0.18 if sd > 0 else XB + 0.18
            if lod == 0:
                t.curve(m, w, (u(corner), PLATE - 0.2), (u(corner - sd * 0.95), JZ + 0.17),
                        (u(corner - sd * 0.9), PLATE - 0.6), 0.14, BRACE, tim, 3, sides=False)


STACK_X = -2.55


def stacks(m, s, lod):
    br, st = s["brick"], s["stone"]
    # Twin shafts set cornerwise on the ridge.
    cy, top = -0.45, 8.75
    foot = RIDGE - 0.75
    base = RIDGE + 0.22
    m.box((XR, cy, (foot + base) / 2), X, Y, Z, (0.7, 1.34, base - foot), br, drop=(-Z,))
    if lod < 2:
        m.box((XR, cy, base + 0.03), X, Y, Z, (0.62, 1.26, 0.06), st, drop=(-Z,))
    d1, d2 = (X + Y).normalized(), (Y - X).normalized()
    a = 0.42
    for dy in (-0.32, 0.32):
        m.box((XR, cy + dy, (base + top) / 2), d1, d2, Z, (a, a, top - base), br, drop=(-Z,))
        z = t.stack_top(m, (XR, cy + dy), d1, d2, a - 0.02, a - 0.02, top, lod, br, st)
        if lod < 2:
            t.pot(m, (XR, cy + dy, z), 0.13, 0.42, lod, s["pots"], s["iron"])
    # The stack outside the +y gable: a broad breast, a weathered shoulder and the shaft.
    y0, y1, top = YR - 0.06, YR + 0.49, 8.2
    ym = (y0 + y1) / 2
    if lod == 2:
        m.box((STACK_X, ym, (DROP + top) / 2), X, Y, Z, (0.8, y1 - y0, top - DROP), br, drop=(-Z,))
        return
    zb, zs, wb, ws = 3.3, 3.85, 1.3, 0.78
    m.box((STACK_X, ym, (DROP + zb) / 2), X, Y, Z, (wb, y1 - y0, zb - DROP), br, drop=(-Z, -Y, Z))
    lo = [(STACK_X - wb / 2, y0, zb), (STACK_X - wb / 2, y1, zb), (STACK_X + wb / 2, y1, zb), (STACK_X + wb / 2, y0, zb)]
    hi = [(STACK_X - ws / 2, y0, zs), (STACK_X - ws / 2, y1, zs), (STACK_X + ws / 2, y1, zs), (STACK_X + ws / 2, y0, zs)]
    m.face([lo[1], lo[2], hi[2], hi[1]], br, Y)
    m.face([lo[0], lo[1], hi[1], hi[0]], st, -X + Z)
    m.face([lo[3], lo[2], hi[2], hi[3]], st, X + Z)
    m.box((STACK_X, ym, (zs + top) / 2), X, Y, Z, (ws, y1 - y0, top - zs), br, drop=(-Z,))
    z = t.stack_top(m, (STACK_X, ym - 0.01), X, Y, ws, y1 - y0 - 0.02, top, lod, br, st)
    t.pot(m, (STACK_X, ym, z), 0.14, 0.44, lod, s["pots"], s["iron"])


def casement(m, w, s, cy, z, ww, h, lights, cols, rows, lod):
    """A leaded casement of `lights` lights: glass, frame, mullions, leads and sill."""
    u0, u1, z1 = cy - ww / 2, cy + ww / 2, z + h
    g = 0.012
    t.flat(m, w, u0, z, u1, z1, g if lod < 2 else 0.02, s["glass"])
    if lod == 2:
        return
    t.ring(m, w, u0, z, u1, z1, 0.055, 0.042 if lod == 0 else g, g, s["frame"], outer=lod == 0)
    if lod:
        return
    lw = ww / lights
    for k in range(1, lights):
        u = u0 + lw * k
        t.block(m, w, u - 0.03, z, u + 0.03, z1, 0.038, s["frame"], base=g, drop=(Z, -Z))
    for k in range(lights):
        a, b = u0 + lw * k + (0.03 if k else 0.0), u0 + lw * (k + 1) - (0.03 if k < lights - 1 else 0.0)
        t.bars(m, w, a, z, b, z1, cols, rows, 0.016, g + 0.006, s["iron"])
    t.block(m, w, u0 - 0.09, z - 0.1, u1 + 0.09, z - 0.045, 0.1, s["frame"])


def door(m, s, lod):
    w = Wall((1, 0, 0), (0, 0, 0))
    y, dw, z0, z1 = DOOR
    a, b = y - dw / 2, y + dw / 2
    if lod == 1:
        t.flat(m, w, a, z0, b, z1, 0.02, s["frame"])
        return
    # Five planks with open joints, two iron straps, a ring handle and a small leaded light.
    t.flat(m, w, a, z0, b, z1, 0.008, s["timber"])
    n = 5
    for k in range(n):
        p0, p1 = a + dw * k / n + 0.007, a + dw * (k + 1) / n - 0.007
        t.flat(m, w, p0, z0 + 0.01, p1, z1, 0.026, s["frame"])
    for z in (z0 + 0.32, z1 - 0.62):
        t.flat(m, w, a + 0.02, z - 0.028, a + dw * 0.78, z + 0.028, 0.034, s["iron"])
    t.flat(m, w, b - 0.17, z0 + 0.88, b - 0.09, z0 + 1.02, 0.036, s["iron"])
    t.flat(m, w, y - 0.13, z1 - 0.46, y + 0.13, z1 - 0.18, 0.03, s["glass"])
    t.bars(m, w, y - 0.13, z1 - 0.46, y + 0.13, z1 - 0.18, 2, 2, 0.016, 0.034, s["iron"])


def build(lod, m, s):
    walls(m, s, lod)
    roofs(m, s, lod)
    timbers(m, s, lod)
    stacks(m, s, lod)
    up, lo, back = Wall((1, 0, 0), (JET, 0, 0)), Wall((1, 0, 0), (0, 0, 0)), Wall((-1, 0, 0), (XB, 0, 0))
    for upper, *c in CASEMENTS:
        casement(m, up if upper or lod == 2 else lo, s, *c, lod)
    # Back: a small two-light window high on the left as you face it (u = -y).
    casement(m, back, s, -1.55, 3.05, 0.8, 0.85, 2, 2, 2, lod)
    left = Wall((0, -1, 0), (0, YL, 0))
    casement(m, left, s, -1.35, 1.12, 0.7, 1.0, 2, 1, 3, lod)
    if lod < 2:
        door(m, s, lod)
        xe, ze = XB - BACK_OUT, SURF - BACK_OUT * MP
        t.gutter(m, xe, ze - 0.03, VERGE_L + 0.02, VERGE_R - 0.02, s["iron"], -1)
        t.downpipe(m, back, -(YR - 0.3), DROP, ze - 0.1, s["iron"], lod, out=0.05, collar=False)
        t.downpipe(m, up, VALLEY, t.THRESHOLD_TOP, 4.3, s["iron"], lod, out=0.075, hopper=True, back=POST - JET)
    return m


if __name__ == "__main__":
    t.build_piece(P, build, LOOKS, HALF, (Vector((XB - 0.05, YL - 0.05, DROP)), Vector((t.FRONT, YR + 0.49, RIDGE))),
                  LOD2_DROPS, __file__,
                  {"door": {"y": DOOR[0], "width": DOOR[1], "sill": DOOR[2]}, "walls": [XB, YL, JET, YR],
                   "ridge": RIDGE, "stackTop": 9.39})
