"""The sharp town bend: road_bend_60_center's road (`_road_bend_trim.py`, unchanged) with a pavement on both sides.
Contract: docs/kit/town-contract.md, "Bends". Paving, arm ends and masks: _town_street.py; ranks and seams:
_town_junction.py.

Frame. Blender: arm 0 along +x, arm 1 turned -60 degrees, the road's arc about C = (6, -RHO) from 90 to 210 degrees. A
pavement strip runs between two arms: it is laid in its own frame with side A along +x at y > 0 (the street's +x end)
and side B the street's -x end turned, as a junction's corner is. The outer strip's frame is the tile's; the inner
strip's is turned by -60 degrees.

Outside. From RUN out, the street's plain run and rounded end. In from there ranks go on to FAN0 past the joint (no
vertex but the stub's own section may lie on the joint plane), then round the arc as wedges about C, full width at
their back and cut narrower toward the kerb. The back is three straight lines, one before each building, that touch the
contract's arc (BACK_R) at 90, 150 and 210 degrees and meet at 120 and 180. Up to EASED ranks from a touching point the
wedges stretch to the line (at most an eighth); between, they end on the arc of the flags' back and a forecourt laid
square to the two buildings, mitred at the corner, fills the rest. The edging runs along the lines.

Inside. The two arms' ranks run on to the bisector and are mitred there, behind one stone at the kerb's turn."""
import math
import os
import random

import bpy
import numpy as np
from mathutils import Matrix

from lib import bake, budgets, collider, export, geom, hexgeo, materials, scene, uv

import _road
import _road_bend as rb
import _road_bend_trim as trim
import _town_junction as tj
import _town_street as ts
from _town_paving import FLAG_W, TILE_M, ranks

Y0, Y1, Y2, TOP, RUN = ts.Y0, ts.Y1, ts.Y2, ts.TOP, ts.RUN
STRIP = tj.STRIP
turn, laid = tj.turn, tj.laid
C, RHO = trim.C, trim.RHO
KERB_R, FLAGS_R, BACK_R = RHO + Y0, RHO + Y1, RHO + Y2
FAN0 = 2.0  # degrees past each joint where the wedges start
EASED = 3  # wedges either side of a touching point that reach the line
S30, C30, T30 = 0.5, math.cos(math.radians(30)), math.tan(math.radians(30))
NOSE_R = RHO - Y0  # the inner kerb's back about C
NOSE = 7.30  # the corner stone's far side, along the bisector
TURN_IN, TURN_OUT = Y1 / T30, Y2 / T30  # where the inner strip's flags and backs meet, along an arm
WALL = 5.655  # the front walls, from the road's centre line: 5 mm behind the forecourt
SHOP_X = 4.70  # the shops' middles, along their arm
LAMP_X, LAMP_D, LAMP_DEG = 9.0, 3.62, 28.5  # on the outer arms; from the centre line; either side of the house
assert abs(KERB_R - 6.714) < 1e-3 and abs(BACK_R - 8.764) < 1e-3 and abs(NOSE_R - 0.214) < 1e-3


def polar(r, deg, c=C):
    return (c[0] + r * math.cos(math.radians(deg)), c[1] + r * math.sin(math.radians(deg)))


def front(t, n, deg):
    """A point of the line whose normal from C points at `deg`: t along it (clockwise), n out from C."""
    a = math.radians(deg)
    return (C[0] + t * math.sin(a) + n * math.cos(a), C[1] - t * math.cos(a) + n * math.sin(a))


def nearest_line(deg):
    return min((90.0, 150.0, 210.0), key=lambda d: abs(d - deg))


def on_line(deg):
    """Where the ray from C meets the flags' back line."""
    return polar(FLAGS_R / math.cos(math.radians(deg - nearest_line(deg))), deg)


# --- the ranks ---------------------------------------------------------------------------------------
RANKS = [(s, u, w) for s in (0, 1) for u, w, _ in ranks(s)]


def kerb_clear(x, r, segments):
    """Whether a point `x` along the kerb's arc keeps 12 mm from the road's own points in LOD0 and LOD1."""
    return all(abs(x / d - round(x / d)) * d > 0.012 for d in (r * math.radians(120) / n for n in segments[:2]))


def draw_row(rng, sections, before, ok, tries=3000):
    """Ranks for `sections` [(length, longest sum over it, shortest)], no rank within six of its repeat, or None."""
    row, out = list(before), []
    for i, (length, high, low) in enumerate(sections):
        for _ in range(tries):
            part = []
            while sum(r[2] for r in part) < length * low:
                part.append(rng.choice([r for r in RANKS if r not in (row + part)[-6:]]))
            if sum(r[2] for r in part) <= length * high and ok(i, part):
                break
        else:
            return None
        row += part
        out.append(part)
    return out


def order_outer(segments):
    """[arm B from RUN in, the four sectors of the arc from 210 to 90 degrees, arm A out to RUN]."""
    arm = RUN - on_line(90 + FAN0)[0]
    near, far = (FLAGS_R * math.radians(d) for d in (30 - FAN0, 30))
    ends = (210 - FAN0, 180.0, 150.0, 120.0)

    def ok(i, part):
        if i in (0, 5):
            return True
        k = (near if i in (1, 4) else far) / sum(r[2] for r in part)
        a = ends[i - 1]
        for r in part[:-1]:
            a -= math.degrees(r[2] * k / FLAGS_R)
            x = KERB_R * math.radians(210 - a)
            if not kerb_clear(x, KERB_R, segments) or not kerb_clear(x - STRIP, KERB_R, segments):
                return False
        return True
    plain_b = [(1, *ranks(1)[i][:2]) for i in (0, 1, 2)]
    plain_a = [(0, *ranks(0)[i][:2]) for i in (3, 4, 5)]
    sections = [(arm, 1.012, 0.988), (near, 1.02, 1.0), (far, 1.02, 1.0), (far, 1.02, 1.0), (near, 1.02, 1.0), (arm, 1.012, 0.988)]
    rng = random.Random(20261227)
    for _ in range(400):
        got = draw_row(rng, sections, plain_b, ok)
        if got and not set(got[-1][-4:]) & set(plain_a):
            return [turned_ranks(rng, p) for p in got]
    raise AssertionError("no order of ranks for the outer strip")


def turned_ranks(rng, row):
    return [(*r, rng.random() < 0.5) for r in row]


STONES = None


def stone_of(u, v):
    """The set's stones under arrays of (u, v) in metres, as numbers."""
    global STONES
    if STONES is None:
        STONES = [(x0, x1, y0, y1) for s in (0, 1) for x0, w, lengths in ranks(s) for x1 in (x0 + w,)
                  for y0, y1 in zip(np.cumsum([0, *lengths[:-1]]) + s * FLAG_W, np.cumsum(lengths) + s * FLAG_W)]
    u = np.mod(u, TILE_M)
    out = np.full(u.shape, -1)
    for i, (x0, x1, y0, y1) in enumerate(STONES):
        out[(u >= x0) & (u < x1) & (v >= y0) & (v < y1)] = i
    return out


def smallest(u, v, cell):
    ids = stone_of(u, v)
    return min(np.bincount(ids[ids >= 0])[np.unique(ids[ids >= 0])]) * cell


def grid(points, cell=0.02):
    xs, ys = zip(*points)
    gx, gy = np.meshgrid(np.arange(min(xs), max(xs), cell) + cell / 2, np.arange(min(ys), max(ys), cell) + cell / 2)
    keep = rb.inside(points, gx, gy)
    return gx[keep], gy[keep], cell * cell


def order_inner():
    """(arm A out from the corner, arm B in to it): the corner rank of each is cut by the stone and the mitre. Of many
    orders, the one whose smallest cut stone is the largest."""
    length = RUN - NOSE * C30
    region = [((NOSE - Y0 * S30) / C30, Y0), (RUN, Y0), (RUN, Y1), (TURN_IN, Y1), (NOSE * C30, NOSE * S30)]
    gx, gy, cell = grid(region)
    rng = random.Random(20261228)
    best = {}
    for sx, plain in ((1, [(0, *ranks(0)[i][:2]) for i in (3, 4, 5)]), (-1, [(1, *ranks(1)[i][:2]) for i in (0, 1, 2)])):
        for _ in range(3000):
            got = draw_row(rng, [(length, 1.09, 1.0)], plain, lambda *_: True, 40)
            if got is None or sx < 0 and set(got[0][-3:]) & set(p[0] for p in best.get(1, (0, []))[1][:3]):
                continue
            row = turned_ranks(rng, got[0])  # from RUN in to the corner
            x, low = RUN, math.inf
            for r in row:
                on = (gx <= x) & (gx > x - r[2])
                x -= r[2]
                if not on.any():
                    low = 0
                    break
                t = gx[on] - x if sx > 0 else x + r[2] - gx[on]
                u, v = laid(r, (t, gy[on] - Y0))
                low = min(low, smallest(u, v, cell))
            xs = inner_joints(row)
            if min(abs(a - b) for a in xs for b in (TURN_IN, TURN_IN + 2 * STRIP, TURN_OUT)) < 0.07 or min(xs) < 6.75:
                continue
            if sx not in best or low > best[sx][0]:
                best[sx] = (low, row)
        print(f"town bend: inner strip, side {sx}: smallest cut stone {best[sx][0]:.4f} m2")
    return best[1][1], best[-1][1]


def inner_joints(row):
    """Joints of an inner arm's ranks between RUN and the corner."""
    out, x = [], RUN
    for r in row[:-1]:
        x -= r[2]
        out.append(x)
    return out


# --- shared parts ------------------------------------------------------------------------------------
def edging(tm, place, inner, joints, lo, hi, u0, lod):
    """The edging along a straight line and the wall under it. `place(t, n)` gives the plan point; `inner` are its inner
    side's points by t, rising, `lo` and `hi` its outer side's ends."""
    def e(t, n):
        return (*place(t, n), TOP), (t + u0, n - Y1 + 2 * FLAG_W)
    joints = sorted(joints)
    joints = [t for i, t in enumerate(joints) if i == 0 or t - joints[i - 1] > 1e-6]
    cuts = [t for t in joints if lo + 0.2 < t < hi - 0.2 and inner[0] + 0.2 < t < inner[-1] - 0.2]
    outer = [lo, *cuts, hi] if lod < 2 else [lo, hi]
    tm.island()
    ends = [inner[0], *outer[1:-1], inner[-1]]
    for a, b, p, q in zip(ends, ends[1:], outer, outer[1:]):
        tm.poly([*(e(t, Y1) for t in inner if a - 1e-9 <= t <= b + 1e-9), e(q, Y2), e(p, Y2)])
    tm.island()
    ts.wall(tm, [place(t, Y2) for t in outer[::-1]], [8 * TILE_M - t for t in outer[::-1]])


def clip(poly, a, b, c):
    """The part of a convex polygon where a x + b y >= c."""
    out = []
    for p, q in zip(poly, poly[1:] + poly[:1]):
        dp, dq = (a * r[0] + b * r[1] - c for r in (p, q))
        if dp >= 0:
            out.append(p)
        if dp * dq < 0:
            k = dp / (dp - dq)
            out.append((p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k))
    return [p for i, p in enumerate(out) if math.dist(p, out[i - 1]) > 1e-7]


# --- the outer strip ---------------------------------------------------------------------------------
def kerb_at(deg, segments):
    """Where the ray from C meets the back of the road's outer kerb, which has `segments` chords."""
    step = 120.0 / segments
    s = min(max(int((deg - 90.0) / step + 1e-9), 0), segments - 1)
    mid = 90.0 + (s + 0.5) * step
    return polar(KERB_R * math.cos(math.radians(step / 2)) / math.cos(math.radians(deg - mid)), deg)


def wedge(tm, rank, a, b, segments, line, foot):
    """A rank between the rays at a and b degrees (a > b), out to the line or to the flags' arc. `foot` are the rays
    beside a forecourt, where a wedge that reaches the line carries the arc's point too."""
    w = rank[2]
    cut_k, cut_b = b + math.degrees(STRIP / KERB_R), b + math.degrees(STRIP / FLAGS_R)
    kerbs = [90.0 + 120.0 * s / segments for s in range(segments, -1, -1)]

    def kerb(deg, u):
        return (*kerb_at(deg, segments), TOP), laid(rank, (u, 0.0))

    def back(deg, u):
        return (*(on_line(deg) if line else polar(FLAGS_R, deg)), TOP), laid(rank, (u, FLAG_W))

    def side(deg, u0, u1):
        if not line or not any(abs(deg - f) < 1e-6 for f in foot):
            return []
        p = polar(FLAGS_R, deg)
        k = (FLAGS_R - KERB_R) / (math.dist(on_line(deg), C) - KERB_R)
        return [((*p, TOP), laid(rank, (u0 + (u1 - u0) * k, FLAG_W * k)))]

    def along(deg):
        return KERB_R * math.radians(a - deg)
    tm.island()
    run = [a, *(d for d in kerbs if cut_k < d < a - 1e-6), cut_k]
    tm.poly([*(kerb(d, along(d)) for d in run), back(cut_b, w - STRIP), back(a, 0.0), *side(a, 0.0, 0.0)])
    tm.island()
    tm.poly([kerb(cut_k, w - STRIP), *(kerb(d, w - KERB_R * math.radians(d - b)) for d in kerbs if b + 1e-6 < d < cut_k),
             kerb(b, w), *side(b, w, w), back(b, w), back(cut_b, w - STRIP)])
    return [a, cut_b, b]


COURTS = {}


def court_uv(key, t, n):
    strip, back, shift = COURTS[key]
    u, v = shift - t, FLAGS_R - n
    if back:
        u, v = TILE_M - u, FLAG_W - v
    return u + 3 * TILE_M, v + strip * FLAG_W


def choose_court(key, rim, deg):
    """Where a forecourt's course lies on the set: of all, the one whose smallest cut stone is the largest."""
    if key in COURTS:
        return
    local = [line_frame(p, deg) for p in rim]
    t, n, cell = grid(local)
    best = None
    for strip in (0, 1):
        for back in (False, True):
            for i in range(200):
                COURTS[key] = (strip, back, TILE_M * i / 200)
                low = smallest(*court_uv(key, t, n), cell)
                if best is None or low > best[0]:
                    best = (low, COURTS[key])
    COURTS[key] = best[1]
    print(f"town bend: forecourt {key}: smallest cut stone {best[0]:.4f} m2")


def seam_band(tm, rim):
    """`_town_junction.seam_band` for an outline with the wedges' cuts on it: of two points STRIP apart one stays on
    its side of the band only and makes no corner of the outline left."""
    n = len(rim)

    def bend(i):
        (ax, ay), (bx, by), (cx, cy) = rim[i - 1], rim[i], rim[(i + 1) % n]
        return abs(math.degrees(math.remainder(math.atan2(cy - by, cx - bx) - math.atan2(by - ay, bx - ax), math.tau)))
    sharp = [bend(i) > 20 for i in range(n)]
    keys = []
    for i in range(n):
        near = [j % n for j in (i - 1, i + 1) if math.dist(rim[i], rim[j % n]) < 1.5 * STRIP]
        if sharp[i] or not any(sharp[j] or j in keys for j in near):
            keys.append(i)
    assert keys[:2] == [0, 1], keys
    lines = []
    for i, j in zip(keys, keys[1:] + keys[:1]):
        (px, py), (qx, qy) = rim[i], rim[j]
        d = math.dist(rim[i], rim[j])
        nx, ny = (py - qy) / d, (qx - px) / d
        lines.append((nx, ny, nx * px + ny * py + (STRIP if i else 0.0)))
    inside = []
    for m, i in enumerate(keys):
        (a, b, c), (d, e, f) = lines[m - 1], lines[m]
        det = a * e - b * d
        inside.append((rim[i][0] + d * STRIP, rim[i][1] + e * STRIP) if abs(det) < 1e-6
                      else ((c * e - b * f) / det, (a * f - c * d) / det))
    tm.island()
    run = 0.0
    for m in range(1, len(keys)):
        i, j = keys[m], keys[(m + 1) % len(keys)]
        side = [rim[k % n] for k in range(i, (j if j else n) + 1)]
        p, q = side[0], side[-1]
        d = math.dist(p, q)

        def along(x, p=p, q=q, d=d, run=run):
            return run + ((x[0] - p[0]) * (q[0] - p[0]) + (x[1] - p[1]) * (q[1] - p[1])) / d
        tm.poly([*(((*x, TOP), (along(x), FLAG_W)) for x in side),
                 *(((*x, TOP), (along(x), FLAG_W + STRIP)) for x in (inside[(m + 1) % len(keys)], inside[m]))])
        run += d
    return inside


def line_frame(p, deg):
    a = math.radians(deg)
    x, y = p[0] - C[0], p[1] - C[1]
    return x * math.sin(a) - y * math.cos(a), x * math.cos(a) + y * math.sin(a)


def straight(tm, sx, row, segments):
    """An outer arm's ranks in the street's frame, between RUN and the ray at FAN0; its joints."""
    kerb = kerb_at(90 + FAN0, segments)
    end = (kerb[0], on_line(90 + FAN0)[0])
    k = (RUN - end[1]) / sum(r[2] for r in row)
    x = end[1] if sx > 0 else -RUN
    out = []
    for i, r in enumerate(row):
        a, b = x, x + r[2] * k
        corner = i == (0 if sx > 0 else len(row) - 1)
        if i == (len(row) - 1 if sx > 0 else 0):
            a, b = (a, RUN) if sx > 0 else (-RUN, b)

        def g(px, y, a=a, r=r):
            return (px, y, TOP), laid(r, ((px - a) / k, y - Y0))
        low = [(a, Y0), (b, Y0)]
        if corner:  # the rank over the joint: the kerb starts to turn under it
            low = [(end[0], kerb[1]), (6.0, Y0), (b, Y0)] if sx > 0 else [(a, Y0), (-6.0, Y0), (-end[0], kerb[1])]
        tm.island()
        tm.poly([*(g(*p) for p in low), g(b, Y1), g(a, Y1)])
        out += [a, b]
        x = b
    return sorted({round(v, 9) for v in out})


def outer(lod, segments, rows):
    """The outer strip in the tile's frame."""
    tm = tj.Tris()
    a_arm, b_arm = tj.Tris(), tj.Tris()
    side_b = lambda p: turn(p, 120.0)  # noqa: E731
    lines = {90.0: [], 150.0: [], 210.0: []}  # the points on each line's inner side, by t
    joints = {90.0: [], 150.0: [], 210.0: []}
    if lod == 2:
        x_in = 6.6
        ts.end(a_arm, 1, x_in)
        ts.end(b_arm, -1, x_in)
        tm.add(a_arm)
        tm.add(b_arm, side_b)
        kerbs = [90.0 + 120.0 * s / segments for s in range(segments + 1)]
        apex = {120.0, 180.0}

        def f(p, r, deg):
            return (*p, TOP), (FLAGS_R * math.radians(210 - deg) + TILE_M, r - KERB_R)
        for lo, hi in zip(kerbs, kerbs[1:]):
            tm.island()
            back = [on_line(d) for d in sorted({lo, hi} | {d for d in apex if lo < d < hi})]
            degs = sorted({lo, hi} | {d for d in apex if lo < d < hi})
            low = [(polar(KERB_R, hi), KERB_R, hi), (polar(KERB_R, lo), KERB_R, lo)]
            up = [(p, math.dist(p, C), d) for p, d in zip(back, degs)]
            if lo == kerbs[0]:  # off the joint plane: on to the arm's own piece
                low[1:] = [low[1], ((x_in, Y0), KERB_R, 90 - math.degrees((x_in - 6) / FLAGS_R))]
                up[0] = ((x_in, Y1), FLAGS_R, 90 - math.degrees((x_in - 6) / FLAGS_R))
            if hi == kerbs[-1]:
                low[:1] = [(side_b((-x_in, Y0)), KERB_R, 210 + math.degrees((x_in - 6) / FLAGS_R)), low[0]]
                up[-1] = (side_b((-x_in, Y1)), FLAGS_R, 210 + math.degrees((x_in - 6) / FLAGS_R))
            tm.poly([f(*p) for p in low + up])
        for d in kerbs[1:-1]:
            lines[nearest_line(d)].append(line_frame(on_line(d), nearest_line(d))[0])
        ends = {90.0: x_in - 6, 210.0: 6 - x_in}
    else:
        b_row, *sectors, a_row = rows
        ts.end(a_arm, 1, RUN, (10.55, 11.2, ts.CX))
        ts.end(b_arm, -1, RUN, (10.55, 11.2, ts.CX))
        a_x = straight(a_arm, 1, a_row, segments)
        b_x = straight(b_arm, -1, b_row, segments)
        tm.add(a_arm)
        tm.add(b_arm, side_b)
        lines[90.0] += [x - 6 for x in a_x]
        lines[210.0] += [x + 6 for x in b_x]
        joints = {90.0: list(lines[90.0]), 150.0: [], 210.0: list(lines[210.0])}
        a = 210.0 - FAN0
        arcs = []
        for i, row in enumerate(sectors):
            stop = (180.0, 150.0, 120.0, 90.0 + FAN0)[i]
            k = (a - stop) / sum(r[2] for r in row)
            rays = [a]
            for r in row:
                rays.append(rays[-1] - r[2] * k)
            rays[-1] = stop
            # Even sectors start at a touching point, odd ones end at one.
            eased = [j < EASED if i % 2 == 0 else j >= len(row) - EASED for j in range(len(row))]
            foot = rays[EASED] if i % 2 == 0 else rays[-1 - EASED]
            arc = []
            for r, p, q, line in zip(row, rays, rays[1:], eased):
                pts = wedge(tm, r, p, q, segments, line, (foot,))
                near = 150.0 if i in (1, 2) else (210.0 if i == 0 else 90.0)
                if line:
                    ts_ = [line_frame(on_line(d), near)[0] for d in pts]
                    lines[near] += ts_
                    joints[near] += [ts_[0], ts_[2]]
                else:
                    arc += pts
            arcs.append((near, foot, sorted(set(arc)), i))
            a = stop
        for near, foot, arc, i in arcs:  # the forecourts, each from its front line round by the arc
            corner = 180.0 if i < 2 else 120.0
            lo, hi = sorted((foot, corner))
            rim = [on_line(lo) if lo != corner else polar(FLAGS_R / C30, corner),
                   on_line(hi) if hi != corner else polar(FLAGS_R / C30, corner), *(polar(FLAGS_R, d) for d in arc[::-1])]
            choose_court(i, rim, near)
            rim = seam_band(tm, rim)
            tm.island()
            tm.poly([((*p, TOP), court_uv(i, *line_frame(p, near))) for p in rim])
        ends = {90.0: RUN - 6, 210.0: 6 - RUN}
    in_c, out_c = FLAGS_R * T30, BACK_R * T30
    for deg, u0 in ((90.0, 6.0), (150.0, 3 * TILE_M), (210.0, 4 * TILE_M - 6.0)):
        lo_in, hi_in = (-in_c, in_c)
        lo, hi = -out_c, out_c
        if deg == 90.0:
            hi_in = hi = ends[deg]
        if deg == 210.0:
            lo_in = lo = ends[deg]
        inner_pts = sorted([lo_in, hi_in, *lines[deg]])
        inner_pts = [t for i, t in enumerate(inner_pts) if i == 0 or t - inner_pts[i - 1] > 1e-6]
        edging(tm, lambda t, n, deg=deg: front(t, n + RHO, deg), inner_pts, joints[deg], lo, hi, u0, lod)
    tm.weld()
    return tm


# --- the inner strip ---------------------------------------------------------------------------------
def biggest_flag():
    return max(((s, u, w, sum(h[:i]), x) for s in (0, 1) for u, w, h in ranks(s) for i, x in enumerate(h)),
               key=lambda f: min(f[2] / 0.6, f[4] / 0.95))


def inner_arm(sx, row, lod):
    """An inner arm in the street's frame, from the mitre to its rounded end toward sx; and the points it puts on the
    corner stone's far side."""
    tm = tj.Tris()
    order = (lambda c: c) if sx > 0 else (lambda c: c[::-1])
    slack = STRIP / C30

    def place(t, y):
        return (t, y)
    if lod == 2:
        ts.end(tm, sx, TURN_OUT)
        joints = []
    else:
        ts.end(tm, sx, RUN, (10.55, 11.2, ts.CX))
        joints = inner_joints(row)
        x = RUN
        for r in row:
            lo, hi = max(x - r[2], NOSE * C30 - 0.1), x
            box = [(lo, Y0), (hi, Y0), (hi, Y1), (lo, Y1)]
            box = clip(clip(box, T30, -1.0, slack), C30, S30, NOSE)

            def g(p, x=x, r=r):
                return (sx * p[0], p[1], TOP), laid(r, (p[0] - x + r[2] if sx > 0 else x - p[0], p[1] - Y0))
            tm.island()
            tm.poly(order([g(p) for p in box]))
            x -= r[2]
        # The joint along the mitre, from the set's own between its strips.
        low = sorted([*(j for j in joints if j < TURN_IN + 2 * STRIP - 1e-6), TURN_IN + slack / T30])
        first = (NOSE * C30 + STRIP * S30, NOSE * S30 - STRIP * C30)

        def m(p):
            along, off = p[0] * C30 + p[1] * S30, p[0] * S30 - p[1] * C30
            return (sx * p[0], p[1], TOP), (sx * along + 4 * TILE_M, FLAG_W - off)
        tm.island()
        tm.poly(order([m(first), *(m((j, j * T30 - slack)) for j in low), m((TURN_IN, Y1)), m((NOSE * C30, NOSE * S30))]))
    pts = [TURN_IN, *([TURN_IN + slack / T30] if lod < 2 else []), *(j for j in joints if j > TURN_IN + 2 * STRIP)]
    end_x = TURN_OUT if lod == 2 else RUN
    if lod == 2:
        def f(x, y):
            return ts.top(sx * x, y, sx, "flags")
        # Half of the paving inside the kerb's turn, which has three chords: the middle one is cut by the bisector.
        nose = [polar(NOSE_R, 270.0, (6.0, RHO)), polar(NOSE_R, 230.0, (6.0, RHO)),
                polar(NOSE_R * math.cos(math.radians(20)), 210.0, (6.0, RHO))]
        tm.island()
        tm.poly(order([f(TURN_IN, Y1), *(f(*p) for p in nose[::-1]), f(TURN_OUT, Y0), f(TURN_OUT, Y1)]))
        tm.island()
        tm.poly(order([ts.top(sx * x, y, sx, "edging") for x, y in ((TURN_IN, Y1), (TURN_OUT, Y1), (TURN_OUT, Y2))]))
        return tm
    pts = sorted([*pts, end_x])
    if sx > 0:
        edging(tm, place, pts, joints, TURN_OUT, RUN, 0.0, lod)
    else:
        edging(tm, place, [-p for p in pts[::-1]], [-j for j in joints], -RUN, -TURN_OUT, 4 * TILE_M, lod)
    return tm


def inner(lod, segments, rows):
    """The inner strip in its own frame: arm A along +x, arm B turned 60 degrees."""
    side_b = lambda p: turn(p, -120.0)  # noqa: E731
    tm = tj.Tris()
    tm.add(inner_arm(1, rows[0] if lod < 2 else None, lod))
    tm.add(inner_arm(-1, rows[1] if lod < 2 else None, lod), side_b)
    if lod < 2:  # one stone inside the kerb's turn, its far joint the set's own
        strip, u, w, v, h = biggest_flag()

        def g(b, t):
            return (b * C30 - t * S30, b * S30 + t * C30, TOP), (u + w - NOSE + b + TILE_M, strip * FLAG_W + v + h / 2 + t)
        half = (NOSE - 2 * Y0) * T30
        arc = [(2 * RHO + NOSE_R * math.cos(math.radians(a)), NOSE_R * math.sin(math.radians(a)))
               for a in (120.0 + 120.0 * s / segments for s in range(segments + 1))]
        tm.island()
        tm.poly([*(g(*p) for p in arc), g(NOSE, -half), g(NOSE, -STRIP), g(NOSE, 0.0), g(NOSE, STRIP), g(NOSE, half)])
    tm.weld()
    return tm


def refine(tm, count, b):
    """Splits the longest edge, in every triangle on it, until there are `count` triangles. The ends the overlay meets
    (side B's turned by b degrees) stay whole, and a split that would leave a sliver is passed over."""
    seam = {tuple(round(c, 4) for c in p) for x, y in ((ts.END_X, Y0), *ts.ARC) for p in ((x, y), turn((-x, y), b))}

    def height(c):
        return 2 * abs(ts.Tris.area(c)) / max(math.dist(c[i][0], c[i - 1][0]) for i in range(3))
    while len(tm.tris) < count:
        edges = {}
        for i, (c, _) in enumerate(tm.tris):
            for e in range(3):
                edges.setdefault(tuple(sorted(tuple(round(v, 6) for v in c[j][0]) for j in (e, (e + 1) % 3))), []).append((i, e))
        for k in sorted(edges, key=lambda k: (-round(math.dist(*k), 4), k)):
            if all(tuple(round(v, 4) for v in p[:2]) in seam for p in k):
                continue
            new = []
            for i, e in edges[k]:
                c, isl = tm.tris[i]
                p, q, o = c[e], c[(e + 1) % 3], c[(e + 2) % 3]
                m = tuple(tuple((x + y) / 2 for x, y in zip(p[j], q[j])) for j in (0, 1))
                new += [((p, m, o), isl), ((m, q, o), isl)]
            if min(height(c) for c, _ in new) > 0.02:
                break
        else:
            raise AssertionError(("no edge left to split", len(tm.tris), count))
        gone = {i for i, _ in edges[k]}
        tm.tris = [t for i, t in enumerate(tm.tris) if i not in gone] + new


def pavement(lod, segments, outer_rows, inner_rows, count=0):
    out = tj.Tris()
    strips = (outer(lod, segments, outer_rows), 120.0, 0.0), (inner(lod, segments, inner_rows), -120.0, -60.0)
    have = sum(len(s[0].tris) for s in strips)
    print(f"town bend: LOD{lod} strips {[len(s[0].tris) for s in strips]} triangles")
    for tm, b, move in strips:
        refine(tm, round(count * len(tm.tris) / have), b)
        out.add(tm, lambda p, move=move: turn(p, move))
    return out


# --- checks ------------------------------------------------------------------------------------------
def on_paving(x, y):
    """Whether the contract paves (x, y); the outside's back is the three lines."""
    if math.sin(math.radians(30)) * x + C30 * y < 0:  # arm 1's half, folded onto arm 0's
        x, y = turn((x, y), 60.0)
        y = -y
    if y < 0 and x > 0 or y == 0:
        y = -y
        kerb = y > Y0 if x >= 6 else math.dist((x, y), (6.0, RHO)) < NOSE_R
        back = y < Y2
    else:
        kerb = y > Y0 if x >= 6 else math.dist((x, y), C) > KERB_R
        back = y < Y2 and line_frame((x, y), 150.0)[1] < BACK_R
    end = x < ts.END_X and not (x > ts.CX and y > ts.CY and math.dist((x, y), (ts.CX, ts.CY)) > ts.R)
    return kerb and back and end


def check_cover(o, lod, segments):
    """The paving's tops lie once over every paved point and over no other, all at TOP. Points within the chord sag of
    the kerb and the ends' arcs are left out."""
    sag = KERB_R * (1 - math.cos(math.radians(60.0 / segments))) + 0.02
    rng = random.Random(11)
    done = 0
    while done < 6000:
        x, y = rng.uniform(-13.9, 13.9), rng.uniform(-13.9, 13.9)
        near = {on_paving(x + dx * sag, y + dy * sag) for dx, dy in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1),
                                                                  (.7, .7), (-.7, .7), (.7, -.7), (-.7, -.7))}
        if len(near) > 1 or (near == {False} and rng.random() < 0.7):
            continue
        got = ts.sample([o], x, y)
        assert len(got) == int(True in near), (o.name, x, y, got)
        done += 1
    tops = [v for p in o.data.polygons if p.normal.z > 0.5 for v in p.vertices]
    assert max(abs(o.data.vertices[i].co.z - TOP) for i in tops) < 1e-6
    print(f"town bend: LOD{lod} paves every point once ({done} points)")


def check_kerb(pave, bed, segments):
    """Every point of the kerb's back on the road, outside and inside, is a point of the paving's outline."""
    want = [polar(r, 90.0 + 120.0 * s / segments) for r in (KERB_R, NOSE_R) for s in range(segments + 1)]
    for name, o in (("road", bed), ("paving", pave)):
        have = [v.co for v in o.data.vertices if abs(v.co.z - TOP) < 1e-5]
        worst = max(min(math.hypot(x - c.x, y - c.y) for c in have) for x, y in want)
        assert worst < 2e-4, (name, worst)


def check_ends(o, lod):
    """Each arm's ends hold the street's outline points and nothing else past CX, and with the street's overlay turned
    onto the arm the plain run carries on. Returns the largest distance (m)."""
    want = {(x, sy * y, z) for x, y in ((ts.END_X, Y0), *ts.ARC) for sy in (1, -1) for z in (TOP, ts.FOOT)}
    worst = 0.0
    for deg in (0.0, 60.0):
        me = o.data.copy()
        me.transform(Matrix.Rotation(math.radians(deg), 4, "Z"))
        arm_o = scene.link(bpy.data.objects.new("check_arm", me))
        outline = [tuple(v.co) for v in me.vertices if v.co.x > ts.CX + 1e-4 and abs(v.co.y) < 5.31
                   and (v.co.x > ts.END_X - 1e-4 or math.hypot(v.co.x - ts.CX, abs(v.co.y) - ts.CY) > ts.R - 1e-4)]
        for w in want:
            if w[0] > ts.CX + 1e-4:
                worst = max(worst, min(math.dist(w, p) for p in outline))
        for p in outline:
            worst = max(worst, min(math.dist(w, p) for w in want))
        over = ts.overlay(lod).obj("check_overlay", o.data.materials[0])
        ts.check_join(arm_o, over)
        for x in (arm_o, over):
            bpy.data.objects.remove(x, do_unlink=True)
    assert worst < 1e-4, (o.name, worst)
    print(f"town bend: LOD{lod} arm ends are the street's to {worst * 1e6:.2f} um")


def write_masks(path, size, road_ao=None):
    """The road's masks as road_bend_60_center has them, and the paving's rows as `_town_junction.write_masks` (the
    road reaches down to v = 0.266 here too)."""
    c = (np.arange(size) + 0.5) / size
    us, vs = np.meshgrid(c, c)
    span = 2 * hexgeo.HEX_R
    wet = np.where(rb.inside(rb.bend_footprint(trim.EDGE), us * span - hexgeo.HEX_R, vs * span - hexgeo.HEX_R), ts.WET, 0.7)
    ao = np.ones((size, size), np.float32) if road_ao is None else road_ao.reshape(size, size).copy()
    pave = vs < 0.255
    wet[pave] = ts.WET
    ao[pave] = 1.0
    depth = 2 * TILE_M - vs * ts.UV_TILES * TILE_M
    walls = (vs >= 0.125) & pave
    ao[walls] = (1.0 - 0.45 * np.clip((depth - 0.10) / 0.28, 0, 1))[walls]
    bake.make_masks(size, np.full(size * size, ts.SNOW, np.float32), wet.astype(np.float32).ravel(), 0.0, None, str(path))
    _, px = bake.load_png(str(path))
    px[:, 3] = ao.ravel()
    bake.write_png(size, px, str(path))


# --- the piece ---------------------------------------------------------------------------------------
def lamps():
    """(x, y) of the lamps: one on each outer arm, two between the house and the shops, one inside the turn."""
    r = RHO + LAMP_D
    return [(LAMP_X, LAMP_D), polar(r, 150 - LAMP_DEG), polar(r, 150 + LAMP_DEG), turn((LAMP_X, -LAMP_D), -60.0),
            (2 * LAMP_D * C30, -LAMP_D)]


def build(piece, generator, tris0, segments):
    out, skip = ts.out_dir(), os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    root = scene.empty(piece)
    mats = {_road.ASPHALT: materials.pbr_material(_road.ASPHALT, materials.srgb("#3a3a3c"), 0.75),
            _road.VERGE_SLOT: materials.pbr_material(_road.VERGE_SLOT, materials.srgb("#4f7d32"), 0.9),
            _road.KERB: materials.pbr_material(_road.KERB, (*_road.KERB_COLOR, 1.0), 0.85),
            _road.PAINT: materials.pbr_material(_road.PAINT, materials.srgb("#e6e2d6"), 0.6),
            ts.PAVING: ts.paving_material()}
    outer_rows, inner_rows = order_outer(segments), order_inner()
    beds, parts = [], []
    for i, n in enumerate(segments):
        name = f"{piece}_lod{i}"
        bed = trim.bend_mesh(trim.EDGE, n).obj(f"{name}_bed", mats, weld=True)
        pt = rb.bend_paint(trim.EDGE, n).obj(f"{name}_paint", mats)
        for o in (bed, pt):
            uv.planar_cap_uv(o)
        road = geom.tri_count(bed) + geom.tri_count(pt)
        pave = pavement(i, n, outer_rows, inner_rows, tris0 - road if i == 0 else 0).obj(f"{name}_pave", mats[ts.PAVING])
        print(f"{name}: road {road}, paving {geom.tri_count(pave)}")
        ts.check_mesh(pave)
        check_cover(pave, i, n)
        check_kerb(pave, bed, n)
        check_ends(pave, i)
        beds.append(bed)
        parts.append((bed, pt, pave))
    bpy.context.view_layer.update()
    density = uv.measure_texel_density(parts[0][2], 1024 * ts.UV_TILES)
    signature = bake.receiver_signature([beds[0]])
    size = _road.MASK_SIZE
    ao = None
    if not skip:
        # The road alone, as road_bend_60_center bakes it: the edge pieces go on with the same shade.
        bake.setup_cycles(samples=64)
        img = bake.new_image(f"{piece}.ao", size, non_color=True)
        bake.bake_to(beds[0], "AO", img, margin=12)
        tmp = bake.save_png(img, str(out / f"{piece}.ao.tmp.png"))
        ao = bake.load_png(tmp)[1][:, 0]
        os.remove(tmp)
    write_masks(out / f"{piece}.masks.png", size, ao)
    lods = [geom.join(list(p), f"{piece}_lod{i}") for i, p in enumerate(parts)]
    tris = ts.finish(piece, root, lods)
    for o in lods:
        _road.verge_normals_up(o)
    errs = [e for o in lods for e in trim.section_errors(o, (0, trim.EDGE))]
    assert not errs, "\n".join(errs)
    budgets.check(tris, "center", piece)
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    for n, (x, y) in enumerate(lamps()):
        export.add_socket(f"anchor-prop-{n}", (x, y, TOP), root, kind="lamp", radius=0.18)
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                           channels={"masks": {"size": size, "colorspace": "linear"}},
                           texelDensityPxPerM=density, profile=[list(p) for p in _road.PROFILE],
                           lanes=[0, trim.EDGE], pavement=ts.measures(),
                           bend={"centre": list(C), "radiusM": RHO, "outerRadii": [KERB_R, FLAGS_R, BACK_R],
                                 "frontLinesDeg": [90, 150, 210], "innerKerbBackR": NOSE_R,
                                 "backsMeetAt": 2 * Y2, "wall": WALL, "shopX": SHOP_X}, skipped=skip)
