"""town_shop: the red-brick shop of the town street (pack `town`; approved refs assets-source/refs/town_street:
ref-1's right building and its back in the front row, ref-3 for the shopfront).

Red brick under a slate roof with its eaves to the street, a brick stack with two clay pots on the -y gable,
two sash windows set 6 cm into the brick under splayed stone lintels, and a painted timber shopfront: two
small-paned display windows either side of a recessed half-glazed door, panelled stallrisers, pilasters, a
blank cream fascia in a green frame and a lead-topped cornice. The back is plain brick with one small window,
a gutter and a downpipe.

The goods in the windows (ref-3: crocks, a pot, folded cloth) are flat shapes standing just before the
glass under the glazing bars, which light up round them at night. Nothing stands behind the panes: they are
opaque, so the shell has no walls there. Frame, envelope and pipeline: _town_buildings.py."""
import math
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

from mathutils import Vector

import _town_buildings as t
from _town_buildings import DROP, SLAB, X, Y, Z, Wall

P = "town_shop"
HALF = 2.7
W = 2.5  # half the wall-to-wall width
VERGE = 2.6
XB = -5.3
SURF, MP = 5.42, math.tan(math.radians(43.0))
OVER = 0.2  # eaves overhang, front and back; the gutters hang outside it
XR = XB / 2
RIDGE = SURF - XR * MP
WALL_TOP = SURF - SLAB / 2
COURSES = 14
REVEAL = 0.06  # how far the sashes stand back in the brick

LOOKS = {
    "brick": ((1.0, 1.0, 1.0), 0.85, (1.0, 0.45, 0.0), "brick"),
    "slate": ((0.14, 0.165, 0.212), 0.7, (1.0, 0.3, 0.0), "plaster"),
    "slate_light": ((0.178, 0.206, 0.262), 0.7, (1.0, 0.3, 0.0), "plaster"),
    "stone": ((0.62, 0.56, 0.45), 0.9, (1.0, 0.4, 0.0), "plaster"),
    "paint": ((0.016, 0.075, 0.034), 0.5, (1.0, 0.3, 0.0), None),
    "cream": ((0.66, 0.6, 0.47), 0.6, (1.0, 0.3, 0.0), None),
    "glass": ((0.2, 0.16, 0.1), 0.2, (0.0, 0.05, 1.0), None),
    "iron": ((0.03, 0.03, 0.032), 0.5, (0.6, 0.15, 0.0), None),
    "pots": ((0.52, 0.27, 0.13), 0.85, (1.0, 0.35, 0.0), "plaster"),
}
LOD2_DROPS = {
    "slate_light": "single paler slates 0.27 m deep up the slope: under a pixel at 400 m (0.31 m)",
    "iron": "gutters and downpipes at most 0.1 m wide: a third of a pixel at 400 m (0.31 m)",
    "pots": "chimney pots 0.26 m and window goods at most 0.3 m across: under a pixel at 400 m (0.31 m)",
}
# Sash windows: (centre u, sill z, width, height), on the front (u = y), the back (u = -y) and the +y gable.
FRONT_SASHES = ((-1.2, 3.42, 0.86, 1.22), (1.2, 3.42, 0.86, 1.22))
BACK_SASH = (1.05, 3.3, 0.72, 0.98)
SIDE_SASH = (1.75, 3.3, 0.72, 0.98)  # u = -x
# Shopfront heights: stallriser top, glass bottom, glass top, fascia top, cornice top.
FLOOR, RISER, G0, G1, FASCIA, CORNICE = t.THRESHOLD_TOP, 0.74, 0.8, 2.38, 2.84, 3.0
SF = 2.12  # half the shopfront's width over its pilasters
PIL = 0.2
LOB_F, LOB_B, LOB_X = 0.62, 0.48, -0.75  # the door recess: half widths at the front and back, the door's x
GX = 0.05  # the display glass


def brick_wall(m, wall, u0, u1, z0, z1, holes, s, lod):
    """A brick rectangle with sash openings, cut on one grid so no edge has a stray vertex, with the
    openings' reveals. `holes`: (u, sill, width, height)."""
    if lod == 2 or not holes:
        t.flat(m, wall, u0, z0, u1, z1, 0.0, s["brick"])
        return
    za, zb = holes[0][1], holes[0][1] + holes[0][3]
    us = [u0, *[e for u, _, w, _ in holes for e in (u - w / 2, u + w / 2)], u1]
    for i, (a, b) in enumerate(zip(us, us[1:])):
        for c, d in ((z0, za), (za, zb), (zb, z1)):
            if i % 2 and c == za:
                continue
            t.flat(m, wall, a, c, b, d, 0.0, s["brick"])
    for u, z, w, h in holes:
        for uu, d in ((u - w / 2, wall.t), (u + w / 2, -wall.t)):
            m.face([wall.p(uu, z), wall.p(uu, z + h), wall.p(uu, z + h, -REVEAL), wall.p(uu, z, -REVEAL)], s["brick"], d)


def sash(m, wall, hole, s, lod, minor=False):
    """A double-hung sash in its opening: glass, a pale frame, the meeting rail and one upright bar, a
    splayed stone lintel and a stone sill."""
    u, z, w, h = hole
    a, b, top = u - w / 2, u + w / 2, z + h
    if lod == 2:
        t.flat(m, wall, a, z, b, top, 0.02, s["glass"])
        if not minor:
            t.flat(m, wall, a - 0.1, top, b + 0.1, top + 0.24, 0.02, s["stone"])
        return
    fr = 0.06
    # LOD1's frame has no returns, so its glass lies in the frame's plane (no gap to see through).
    t.flat(m, wall, a + fr, z + fr, b - fr, top - fr, -REVEAL if lod == 0 else -0.02, s["glass"])
    t.ring(m, wall, a + fr, z + fr, b - fr, top - fr, fr, -0.02, -REVEAL if lod == 0 else -0.02, s["cream"], outer=False)
    if lod == 0:
        mid = z + h * 0.5
        t.block(m, wall, a + fr, mid - 0.025, b - fr, mid + 0.025, -0.03, s["cream"], base=-REVEAL)
        for c, d, o in ((z + fr, mid - 0.025, 0.012), (mid + 0.025, top - fr, 0.014)):
            t.flat(m, wall, u - 0.016, c, u + 0.016, d, o - REVEAL, s["cream"])
    # Lintel: its ends splay up and out.
    lo = [(a - 0.03, top), (b + 0.03, top), (b + 0.13, top + 0.23), (a - 0.13, top + 0.23)]
    m.face([wall.p(*q, 0.03) for q in lo], s["stone"], wall.n)
    if lod == 0:
        for k, d in ((0, -Z), (1, wall.t), (2, Z), (3, -wall.t)):
            p, q = lo[k], lo[(k + 1) % 4]
            back = -REVEAL if k == 0 else 0.0
            m.face([wall.p(*p, 0.03), wall.p(*q, 0.03), wall.p(*q, back), wall.p(*p, back)], s["stone"], d)
    t.block(m, wall, a - 0.08, z - 0.13, b + 0.08, z, 0.09, s["stone"], base=0.0)
    m.face([wall.p(a, z, 0.0), wall.p(b, z, 0.0), wall.p(b, z, -REVEAL), wall.p(a, z, -REVEAL)], s["stone"], Z)


def shell(m, s, lod):
    front, back = Wall((1, 0, 0), (0, 0, 0)), Wall((-1, 0, 0), (XB, 0, 0))
    # Front: the upper storey and the two piers beside the shopfront.
    zb = CORNICE - 0.1
    brick_wall(m, front, -W, W, zb, WALL_TOP, FRONT_SASHES, s, lod)
    for a, b in ((-W, -SF + 0.02), (SF - 0.02, W)):
        t.flat(m, front, a, DROP, b, zb, 0.0, s["brick"])
    brick_wall(m, back, -W, W, DROP, WALL_TOP, (BACK_SASH,), s, lod)
    # Gables: below the eaves a (pierced) rectangle, above them the triangle under the roof.
    for n in (-1, 1):
        w = Wall((0, n, 0), (0, n * W, 0))
        u = sorted((w.t.x * XB, 0.0))
        brick_wall(m, w, *u, DROP, WALL_TOP, (SIDE_SASH,) if n > 0 else (), s, lod)
        m.face([w.p(u[0], WALL_TOP), w.p(u[1], WALL_TOP), w.p(sum(u) / 2, RIDGE - 0.08)], s["brick"], w.n)
    for h, w in [(h, front) for h in FRONT_SASHES] + [(BACK_SASH, back), (SIDE_SASH, Wall((0, 1, 0), (0, W, 0)))]:
        sash(m, w, h, s, lod, minor=w is not front)


def slates(m, s, sw, e, r, lod):
    """The paler slates of ref-1's roof: seeded runs of one or two slates per course, 5 mm over the course they
    lie on, on the same half-bond grid. LOD1 keeps every other course's."""
    rng = random.Random(f"{P} {e.x:.2f}")
    step = (r - e) / COURSES
    u = step.normalized()
    nrm = Vector((-u.y, u.x)) if u.x > 0 else Vector((u.y, -u.x))
    unit = 2 * VERGE / 12
    for k in range(COURSES - 1):
        a = e + step * k + nrm * ((t.KICK if lod == 0 else 0.0) + 0.005)
        b = e + step * (k + 1) + nrm * 0.005
        i = rng.randrange(3)
        while i < 11:
            w = rng.choice((1, 1, 2))
            y0 = -VERGE + unit * (i + 0.5 * (k % 2))
            y1 = min(y0 + unit * w, VERGE)
            clear = abs((a.x + b.x) / 2 - XR) > 0.75 or y0 > -1.9  # the stack stands on the rest
            if clear and (lod == 0 or k % 2 == 0):
                m.face([sw.at(a, y0), sw.at(a, y1), sw.at(b, y1), sw.at(b, y0)], s["slate_light"], sw.dir(nrm))
            i += w + rng.choice((2, 3, 4))


def roof(m, s, lod):
    sw = t.Sweep((0, 0, 0), X, Y)
    n = COURSES if lod == 0 else 0
    y0, y1 = (lambda z: -VERGE), (lambda z: VERGE)
    verge = ((-VERGE, -W), (W, VERGE))
    for e, wall in ((OVER, 0.0), (XB - OVER, XB)):
        t.slope(m, s["slate"], sw, (e, SURF - OVER * MP), (XR, RIDGE), n, y0, y1, (True, True),
                (wall, -W, W), verge)
        if lod < 2:
            slates(m, s, sw, Vector((e, SURF - OVER * MP)), Vector((XR, RIDGE)), lod)
    if lod == 0:
        t.ridge_cap(m, s["slate"], sw, (XR, RIDGE), (MP, MP), -VERGE - 0.01, VERGE + 0.01)
    if lod < 2:
        ze = SURF - OVER * MP - 0.03
        t.gutter(m, OVER, ze, -VERGE + 0.02, VERGE - 0.02, s["iron"], 1)
        t.gutter(m, XB - OVER, ze, -VERGE + 0.02, VERGE - 0.02, s["iron"], -1)
        t.downpipe(m, Wall((1, 0, 0), (0, 0, 0)), -W + 0.13, FLOOR, ze - 0.05, s["iron"], lod, out=0.04)
        t.downpipe(m, Wall((-1, 0, 0), (XB, 0, 0)), W - 0.2, DROP, ze - 0.05, s["iron"], lod, out=0.04)


def stack(m, s, lod):
    """The stack on the -y gable: a shallow breast up the outside of the wall, then the shaft astride the
    ridge."""
    y0, y1, top, sx = -2.63, -2.03, 8.62, 0.96
    ym = (y0 + y1) / 2
    m.box((XR, (y0 - W) / 2, (DROP + SURF) / 2), X, Y, Z, (sx, -W - y0, SURF - DROP), s["brick"], drop=(-Z, Y, Z))
    m.box((XR, ym, (SURF + top) / 2), X, Y, Z, (sx, y1 - y0, top - SURF), s["brick"], drop=(-Z,))
    z = t.stack_top(m, (XR, ym), X, Y, sx, y1 - y0, top, lod, s["brick"], s["stone"])
    if lod < 2:
        for dx in (-0.24, 0.24):
            t.pot(m, (XR + dx, ym, z), 0.13, 0.42, lod, s["pots"], s["iron"])


def goods(m, w, s, a, side):
    """Crocks, a flowerpot and folded cloth standing on the window bottom, `a` the window's left edge."""
    g = 0.005

    def shape(u, pts, slot, z=G0):
        m.face([w.p(u + p, z + q, g) for p, q in pts], s[slot], w.n)
    # A salt-glazed crock: a pale foot under a brown shoulder and rim (ref-3).
    foot = [(-0.08, 0), (0.08, 0), (0.115, 0.13), (-0.115, 0.13)]
    shoulder = [(-0.115, 0.13), (0.115, 0.13), (0.07, 0.26), (-0.07, 0.26)]
    pot = [(-0.07, 0), (0.07, 0), (0.105, 0.19), (-0.105, 0.19)]
    us = (0.2, 0.5, 0.8) if side < 0 else (1.02, 0.74, 0.45)
    for u, k in ((us[0], 1.0), (us[2], 0.82)):
        shape(a + u, [(p * k, q * k) for p, q in foot], "stone")
        shape(a + u, [(p * k, q * k) for p, q in shoulder], "pots")
    shape(a + us[1], pot, "pots")
    u = a + (1.1 if side < 0 else 0.17)
    for k, slot in enumerate(("cream", "slate", "pots")):
        shape(u, [(-0.12, 0), (0.12, 0), (0.12, 0.042), (-0.12, 0.042)], slot, G0 + k * 0.045)


def shopfront(m, s, lod):
    front = Wall((1, 0, 0), (0, 0, 0))
    pt = s["paint"]
    # Threshold in front of the wall; the recess carries it back to the door.
    m.box((t.FRONT / 2, 0, (DROP + FLOOR) / 2), X, Y, Z, (t.FRONT, 2 * W, FLOOR - DROP), s["stone"], drop=(-X, -Z))
    if lod == 2:
        t.flat(m, front, -SF, FLOOR, SF, G0, 0.1, pt)
        t.flat(m, front, -SF, G0, SF, G1, 0.1, s["glass"])
        t.flat(m, front, -SF, G1, SF, CORNICE, 0.1, pt)
        t.flat(m, front, -SF + 0.1, G1 + 0.08, SF - 0.1, FASCIA - 0.06, 0.12, s["cream"])
        for y, d in ((-SF, -Y), (SF, Y)):
            m.face([(0, y, FLOOR), (0.1, y, FLOOR), (0.1, y, CORNICE), (0, y, CORNICE)], pt, d)
        t.flat(m, front, -LOB_F, FLOOR, LOB_F, G1, 0.12, pt)
        m.face([(0, -SF, CORNICE), (0, SF, CORNICE), (0.1, SF, CORNICE), (0.1, -SF, CORNICE)], pt, Z)
        return
    win = Wall((1, 0, 0), (GX, 0, 0))
    post = 0.09
    for side in (-1, 1):
        a, b = sorted((side * (LOB_F + post), side * (SF - PIL)))
        # Panelled stallriser, sill, glass and glazing bars.
        t.flat(m, front, a, FLOOR, b, RISER, 0.1, pt)
        t.block(m, front, a, RISER, b, G0, 0.17, pt)
        t.flat(m, win, a, G0, b, G1, 0.0, s["glass"])
        if lod == 0:
            t.ring(m, front, a + 0.13, FLOOR + 0.13, b - 0.13, RISER - 0.1, 0.045, 0.125, 0.1, pt, wall_out=0.1)
            t.bars(m, win, a, G0, b, G1, 4, 4, 0.034, 0.03, pt)
            goods(m, win, s, a, side)
        # Pilaster with a base block and a head block, and the post at the recess.
        p0, p1 = sorted((side * (SF - PIL), side * SF))
        t.block(m, front, p0, FLOOR, p1, G1, 0.16, pt, drop=(Z, -Z))
        if lod == 0:
            t.block(m, front, p0 - 0.012, FLOOR, p1 + 0.012, FLOOR + 0.24, 0.185, pt, drop=(-Z,))
            t.block(m, front, p0 - 0.012, G1 - 0.13, p1 + 0.012, G1, 0.185, pt, drop=(Z,))
        c0, c1 = sorted((side * LOB_F, side * (LOB_F + post)))
        t.block(m, front, c0, FLOOR, c1, G1, 0.13, pt, drop=(Z, -Z))
        # The return of the window into the recess.
        q = Vector((0.0, side * LOB_F, 0.0)), Vector((LOB_X, side * LOB_B, 0.0))
        o, e = q if side < 0 else q[::-1]
        d = (e - o).normalized()
        r = Wall(Vector((d.y, -d.x, 0.0)), o)
        ln = (e - o).length
        t.flat(m, r, 0, FLOOR, ln, RISER, 0.0, pt)
        if lod == 0:
            t.block(m, r, 0, RISER, ln, G0, 0.03, pt)
        else:
            t.flat(m, r, 0, RISER, ln, G0, 0.0, pt)
        t.flat(m, r, 0, G0, ln, G1, 0.0, s["glass"])
        if lod == 0:
            t.bars(m, r, 0, G0, ln, G1, 2, 4, 0.034, 0.02, pt)
    # Recess: floor, ceiling, and the back with its door.
    plan = [(0, -LOB_F), (0, LOB_F), (LOB_X, LOB_B), (LOB_X, -LOB_B)]
    m.face([(x, y, FLOOR) for x, y in plan], s["stone"], Z)
    m.face([(x, y, G1) for x, y in plan], pt, -Z)
    dr = Wall((1, 0, 0), (LOB_X, 0, 0))
    t.flat(m, dr, -LOB_B, FLOOR, LOB_B, G1, 0.0, pt)
    dw, dz0, dz1 = 0.4, FLOOR + 0.02, 2.02
    t.flat(m, dr, -dw + 0.02, dz1 + 0.08, dw - 0.02, G1 - 0.05, 0.004, s["glass"])  # the light over the door
    for sd in (-1, 1):
        a, b = sorted((sd * 0.045, sd * 0.29))
        t.flat(m, dr, a, 1.12, b, dz1 - 0.12, 0.034 if lod == 0 else 0.01, s["glass"])
    if lod == 0:
        t.block(m, dr, -dw, dz0, dw, dz1, 0.03, pt, drop=(-Z,))
        for sd in (-1, 1):
            a, b = sorted((sd * 0.045, sd * 0.29))
            t.block(m, dr, a, dz0 + 0.16, b, 0.88, 0.045, pt, base=0.03)
        t.flat(m, dr, -0.13, 0.96, 0.13, 1.03, 0.036, s["iron"])
        t.flat(m, dr, -dw + 0.03, 0.98, -dw + 0.075, 1.2, 0.038, s["iron"])
    # Fascia: a green frame round a blank cream board; the lead-topped cornice over it.
    t.block(m, front, -SF, G1, SF, FASCIA, 0.15, pt, drop=(Z,))
    if lod == 0:
        t.ring(m, front, -SF + 0.09, G1 + 0.08, SF - 0.09, FASCIA - 0.06, 0.05, 0.185, 0.155, pt, wall_out=0.15)
        t.block(m, front, -SF - 0.03, FASCIA, SF + 0.03, FASCIA + 0.08, 0.26, pt, drop=(Z,))
    t.flat(m, front, -SF + 0.09, G1 + 0.08, SF - 0.09, FASCIA - 0.06, 0.155, s["cream"])
    t.block(m, front, -SF - 0.08, FASCIA + (0.08 if lod == 0 else 0.0), SF + 0.08, CORNICE, 0.33, s["slate"])


def build(lod, m, s):
    shell(m, s, lod)
    roof(m, s, lod)
    stack(m, s, lod)
    shopfront(m, s, lod)
    return m


if __name__ == "__main__":
    t.build_piece(P, build, LOOKS, HALF, (Vector((XB - 0.05, -2.63, DROP)), Vector((t.FRONT, W + 0.05, RIDGE))),
                  LOD2_DROPS, __file__,
                  {"door": {"y": 0.0, "width": 0.8, "sill": FLOOR, "x": LOB_X}, "walls": [XB, -W, 0.0, W],
                   "ridge": RIDGE, "stackTop": 9.26})
