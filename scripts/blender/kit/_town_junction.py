"""The town junction: road_junction_center's road (`_road_bend.py`, unchanged) with a pavement round each of its
three corners. Contract: docs/kit/town-contract.md, "Junction". Paving, arm ends and masks: _town_street.py.

Frame. Blender. One corner is built, between the arms at 0 and +120 degrees (runtime edges 0 and 4; its bisector,
at 60 degrees, points at the middle of edge 5), and turned by 120 degrees for the others, so the piece is exactly
three-fold symmetric. Side A of the corner lies along the arm at 0 degrees, side B along the other. In B's own arm
frame it is the pavement at y < 0, so B is the street's -x end turned by -60 degrees, never A mirrored: that is
what the overlay continues.

Paving. From RUN out, each arm holds the street's plain run and its rounded end (`_town_street.end`). In from
there the ranks go on, shuffled, to the mouth (x = 4), where the kerb starts to turn, and then round the corner as
a fan of ranks cut to wedges about the kerb's own centre F: the kerb's back there has radius FAN_R, and a rank is
FLAG_W deep, so the fan ends where the straight flags do. A wedge keeps its flags' size along the arc and is cut on
one side; a STRIP-wide band carries the rank's own joint along the cut. Behind the fan the forecourt is laid in
courses square to the building, cut by the fan and the arms' flags. The edging leaves the arms where the
forecourt meets the building and runs along its threshold.

The building's front wall stands WALL_R from the centre on the bisector; its threshold's front, THRESHOLD_R, is
where the paving ends."""
import math
import os
import random

import bpy
import numpy as np
from mathutils import Matrix

from lib import bake, budgets, collider, export, geom, hexgeo, materials, scene, uv

import _road
import _road_bend as rb
import _town_street as ts
from _town_paving import EDGING_W, FLAG_W, TILE_M, ranks

Y0, Y1, Y2, TOP, RUN = ts.Y0, ts.Y1, ts.Y2, ts.TOP, ts.RUN
WALL_R = 8.10
THRESHOLD_R = WALL_R - 0.35
S60, C60 = math.sin(math.radians(60)), math.cos(math.radians(60))
F = (rb.MOUTH, _road.ROAD_WIDTH / 2 + rb.RHO_F)
FAN_R = rb.RHO_F - _road.KERB_W
FAN_IN = FAN_R - FLAG_W
ARC = FAN_R * math.radians(60)
STRIP = 0.022
FRONT_IN = THRESHOLD_R - EDGING_W
# Along an arm: where the edging's outer and inner lines turn to follow the threshold.
TURN_OUT, TURN_IN = (THRESHOLD_R - Y2 * S60) / C60, (FRONT_IN - Y1 * S60) / C60
LAMP_X = 9.0
assert abs(math.hypot(*F) - 8.0) < 1e-9 and abs(F[1] - FAN_IN - Y1) < 1e-9


def turn(p, deg):
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return (p[0] * c - p[1] * s, p[0] * s + p[1] * c, *p[2:])


def side_b(p):
    """A point of side B from the street's frame (x < 0, y > 0)."""
    return turn(p, -60.0)


class Tris(ts.Tris):
    def add(self, other, move=lambda p: p):
        k = self.islands + 1
        self.tris += [(tuple((move(p), t) for p, t in c), i + k) for c, i in other.tris]
        self.islands = k + other.islands

    def weld(self):
        """Gives corners that meet the same coordinates to the last bit."""
        seen = []

        def one(p):
            for q in seen:
                if math.dist(p, q) < 1e-5:
                    return q
            seen.append(p)
            return p
        self.tris = [(tuple((one(p), t) for p, t in c), i) for c, i in self.tris]

    def refine(self, count):
        """`_town_street.Tris.refine` with the seams of this corner's two ends: the longest edge is split until
        there are `count` triangles, and the ends the overlay meets stay whole."""
        ends = [(ts.END_X, Y0), *ts.ARC]
        seam = {tuple(round(c, 4) for c in p) for x, y in ends for p in ((x, y), side_b((-x, y)))}

        def key(p):
            return tuple(round(c, 6) for c in p[0])

        def fixed(p, q):
            return all(tuple(round(c, 4) for c in e[:2]) in seam for e in (p, q))
        while len(self.tris) < count:
            edges = {}
            for i, (c, _) in enumerate(self.tris):
                for e in range(3):
                    edges.setdefault(tuple(sorted((key(c[e]), key(c[(e + 1) % 3])))), []).append((i, e))
            length = {k: round(math.dist(*k), 4) for k in edges}
            longest = [0.0] * len(self.tris)
            for k, v in edges.items():
                for i, _ in v:
                    longest[i] = max(longest[i], length[k])
            k = max((k for k, v in edges.items() if not fixed(*k) and all(length[k] >= longest[i] for i, _ in v)),
                    key=lambda k: (length[k], k))
            new = []
            for i, e in edges[k]:
                c, isl = self.tris[i]
                p, q, r = c[e], c[(e + 1) % 3], c[(e + 2) % 3]
                m = tuple(tuple((a + b) / 2 for a, b in zip(p[j], q[j])) for j in (0, 1))
                new += [((p, m, r), isl), ((m, q, r), isl)]
            gone = {i for i, _ in edges[k]}
            self.tris = [t for i, t in enumerate(self.tris) if i not in gone] + new


# --- the ranks ---------------------------------------------------------------------------------------
def order_ranks(segments):
    """(arm A outward from the mouth, the fan from B to A, arm B from RUN in to the mouth), each a list of
    (strip, u, width, turned). Every rank of the set is laid twice, repeats as far apart as they come. The arms'
    ranks are fitted to their length (under 1 %) and the fan's are at least as wide as their wedges."""
    pool = [(s, u, w) for s in (0, 1) for u, w, _ in ranks(s)] * 2
    length = RUN - rb.MOUTH
    best = None
    rng = random.Random(20261227)
    for _ in range(200000):
        row = pool[:]
        rng.shuffle(row)
        b, fan, a = row[:9], row[9:15], row[15:]
        if any(abs(sum(r[2] for r in x) / length - 1) > 0.01 for x in (a, b)) or sum(r[2] for r in fan) < ARC:
            continue
        # No joint close to where the edging turns off the arms.
        if min(abs(x - t) for x in rank_xs(a) + [-x for x in rank_xs(b, -RUN)] for t in (TURN_IN, TURN_OUT, 6.0)) < 0.07:
            continue
        # No wedge's cut close to a point of the kerb: a sliver.
        cuts, x = [], 0.0
        for r in fan[:-1]:
            x += r[2] * ARC / sum(q[2] for q in fan)
            cuts += [x, x - STRIP]
        if any(abs(c / (ARC / n) - round(c / (ARC / n))) * ARC / n < 0.012 for c in cuts for n in segments[:2]):
            continue
        # The plain runs beyond hold strip 0 from its fourth rank (A) and strip 1 back from its third (B).
        whole = [(1, *ranks(1)[i][:2]) for i in (0, 1, 2)] + row + [(0, *ranks(0)[i][:2]) for i in (3, 4, 5)]
        gap = min(j - i for i in range(30) for j in range(i + 1, 30) if whole[i] == whole[j])
        if best is None or gap > best[0]:
            best = (gap, row)
    seen, out = {}, []
    for r in best[1]:
        seen[r] = seen.get(r, rng.randrange(2)) + 1
        out.append((*r, seen[r] % 2 == 0))
    print(f"town junction: a rank meets its repeat no nearer than {best[0]} ranks")
    return out[15:], out[9:15], out[:9]


def rank_xs(row, x=rb.MOUTH):
    """The joints of an arm's ranks, from x on."""
    k = (RUN - rb.MOUTH) / sum(r[2] for r in row)
    xs = [x]
    for r in row:
        xs.append(xs[-1] + r[2] * k)
    return xs


def laid(rank, t):
    """The set's (u, v) of a point t = (along, across) of a rank, from its corner at the kerb."""
    strip, u, w, back = rank
    p = (u + t[0], strip * FLAG_W + t[1])
    return (2 * u + w - p[0], (2 * strip + 1) * FLAG_W - p[1]) if back else p


# --- one corner --------------------------------------------------------------------------------------
def at(r, deg):
    a = math.radians(deg)
    return (F[0] + r * math.cos(a), F[1] + r * math.sin(a))


def kerb_at(deg, segments):
    """Where the ray from F meets the back of the road's kerb, which has `segments` chords."""
    step = 60.0 / segments
    s = min(int((deg - 210.0) / step + 1e-9), segments - 1)
    mid = 210.0 + (s + 0.5) * step
    return at(FAN_R * math.cos(math.radians(step / 2)) / math.cos(math.radians(deg - mid)), deg)


def fan(tm, row, segments):
    """The wedges, and the points of their inner side from B round to A."""
    k = math.degrees(ARC / sum(r[2] for r in row) / FAN_R)
    inner, a = [], 210.0
    kerbs = [210.0 + 60.0 * s / segments for s in range(segments + 1)]
    for n, rank in enumerate(row):
        b = 270.0 if n == len(row) - 1 else a + rank[2] * k
        cut_out, cut_in = b - math.degrees(STRIP / FAN_R), b - math.degrees(STRIP / FAN_IN)

        def out(deg, u):
            return (*kerb_at(deg, segments), TOP), laid(rank, (u, 0.0))

        def inn(deg, u):
            return (*at(FAN_IN, deg), TOP), laid(rank, (u, FLAG_W))
        tm.island()
        run = [a, *(d for d in kerbs if a + 1e-6 < d < cut_out), cut_out]
        tm.poly([*(out(d, FAN_R * math.radians(d - a)) for d in run),
                 inn(cut_in, FAN_IN * math.radians(cut_in - a)), inn(a, 0.0)])
        w = rank[2]
        tm.island()
        tm.poly([out(cut_out, w - STRIP), *(out(d, w - FAN_R * math.radians(b - d)) for d in kerbs if cut_out < d < b - 1e-6),
                 out(b, w), inn(b, w), inn(cut_in, w - STRIP)])
        inner += [at(FAN_IN, a), at(FAN_IN, cut_in)]
        a = b
    return inner + [at(FAN_IN, 270.0)]


def arm(sx, row, lod):
    """An arm's pavement in the street's frame from the mouth to its rounded end toward sx, without the piece of
    edging along the threshold; and the joints on its flags' inner line between the mouth and TURN_IN."""
    tm = Tris()
    turns = sorted((sx * TURN_IN, sx * TURN_OUT))

    def f(x, y):
        return ts.top(x, y, sx, "flags")

    def e(x, y):
        return ts.top(x, y, sx, "edging")
    lo, hi = sorted((sx * rb.MOUTH, sx * RUN))
    if lod == 2:
        ts.end(tm, sx, TURN_OUT)
        x0, x1 = sorted((sx * rb.MOUTH, sx * TURN_OUT))
        tm.island()
        tm.poly([f(x0, Y0), f(x1, Y0), f(x1, Y1), f(sx * TURN_IN, Y1), f(x0, Y1)])
        return tm, []
    ts.end(tm, sx, RUN, (10.55, 11.2, ts.CX))
    xs = rank_xs(row, lo)
    xs[-1] = hi
    for rank, a, b in zip(row, xs, xs[1:]):
        k = rank[2] / (b - a)

        def g(x, y):
            return (x, y, TOP), laid(rank, ((x - a) * k, y - Y0))
        tm.island()
        tm.poly([g(a, Y0), g(b, Y0), g(b, Y1), *(g(x, Y1) for x in turns[::-1] if a < x < b), g(a, Y1)])
    on = sorted([sx * TURN_OUT, *(x for x in xs if sx * x > TURN_OUT)])
    outer = on if lod == 0 else [on[0], on[len(on) // 2], on[-1]]
    tm.island()
    if lod == 0:
        for a, b in zip(on, on[1:]):
            tm.poly([e(a, Y1), e(b, Y1), e(b, Y2), e(a, Y2)])
    else:
        tm.poly([*(e(x, Y1) for x in on), *(e(x, Y2) for x in outer[::-1])])
    tm.island()
    ts.wall(tm, [(x, Y2) for x in outer[::-1]], [4 * TILE_M - x for x in outer[::-1]])
    return tm, [x for x in xs if rb.MOUTH + 1e-6 < sx * x < TURN_IN]


def seam_band(tm, rim):
    """A STRIP-wide band inside the forecourt's outline, but for its first side (the front), and the outline left.
    It carries the set's own joint between its two strips."""
    n = len(rim)
    lines = []
    for i, (p, q) in enumerate(zip(rim, rim[1:] + rim[:1])):
        d = math.dist(p, q)
        nx, ny = (p[1] - q[1]) / d, (q[0] - p[0]) / d
        lines.append((nx, ny, nx * p[0] + ny * p[1] + (STRIP if i else 0.0)))
    inner = []
    for i in range(n):
        (a, b, c), (d, e, f) = lines[i - 1], lines[i]
        det = a * e - b * d
        if abs(det) < 1e-6:
            inner.append((rim[i][0] + d * STRIP, rim[i][1] + e * STRIP))
        else:
            inner.append(((c * e - b * f) / det, (a * f - c * d) / det))
    tm.island()
    run = 0.0
    for i in range(1, n):
        p, q, r, o = rim[i], rim[(i + 1) % n], inner[(i + 1) % n], inner[i]
        d = math.dist(p, q)
        k = [((x[0] - p[0]) * (q[0] - p[0]) + (x[1] - p[1]) * (q[1] - p[1])) / d for x in (o, r)]
        tm.poly([((*p, TOP), (run, FLAG_W)), ((*q, TOP), (run + d, FLAG_W)),
                 ((*r, TOP), (run + k[1], FLAG_W + STRIP)), ((*o, TOP), (run + k[0], FLAG_W + STRIP))])
        run += d
    return inner


COURT = {}


def choose_court():
    """Where the forecourt's course lies on the set, (strip, half turn, shift along u): of all, the one whose
    smallest cut stone is the largest. The forecourt is convex, so each stone is clipped side by side."""
    outline = [(TURN_IN, Y1), side_b((-TURN_IN, Y1)), *(at(FAN_IN, 210.0 + 4 * i) for i in range(16))]
    local = [(-(x * S60 - y * C60), FRONT_IN - (x * C60 + y * S60)) for x, y in outline]
    best = None
    for strip in (0, 1):
        stones = []
        for u, w, lengths in ranks(strip):
            v = 0.0
            for h in lengths:
                stones.append((u, u + w, v, v + h))
                v += h
        for back in (False, True):
            for i in range(200):
                shift = TILE_M * i / 200
                low = math.inf
                for u0, u1, v0, v1 in stones:
                    if back:
                        u0, u1, v0, v1 = TILE_M - u1, TILE_M - u0, FLAG_W - v1, FLAG_W - v0
                    for m in (-2, -1, 0, 1):
                        x0, x1 = u0 - shift + m * TILE_M, u1 - shift + m * TILE_M
                        poly = [(x0, v0), (x1, v0), (x1, v1), (x0, v1)]
                        for p, q in zip(local, local[1:] + local[:1]):
                            side = [(q[0] - p[0]) * (c[1] - p[1]) - (q[1] - p[1]) * (c[0] - p[0]) for c in poly]
                            cut = []
                            for j, c in enumerate(poly):
                                if side[j - 1] * side[j] < 0:
                                    k = side[j - 1] / (side[j - 1] - side[j])
                                    cut.append(tuple(a + (b - a) * k for a, b in zip(poly[j - 1], c)))
                                if side[j] >= 0:
                                    cut.append(c)
                            poly = cut
                            if not poly:
                                break
                        area = abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))) / 2
                        if area > 1e-6:
                            low = min(low, area)
                if best is None or low > best[0]:
                    best = (low, strip, back, shift)
    print(f"town junction: forecourt course {best[1:]}, smallest cut stone {best[0]:.4f} m2")
    COURT.update(strip=best[1], back=best[2], shift=best[3])


def laid_court(t, r):
    """The set's (u, v) of the forecourt's point t toward side A and r out from the centre."""
    u, v = COURT["shift"] - t, FRONT_IN - r
    if COURT["back"]:
        u, v = TILE_M - u, FLAG_W - v
    return u + 2 * TILE_M, v + COURT["strip"] * FLAG_W


def corner(lod, segments, rows):
    """One corner's pavement."""
    a_row, fan_row, b_row = rows
    tm = Tris()
    a, a_on = arm(1, a_row, lod)
    b, b_on = arm(-1, b_row, lod)
    tm.add(a)
    tm.add(b, side_b)
    if lod == 2:
        # One chord of kerb, one of flags: the ranks are far under a pixel at LOD2's distance.
        ring = [at(FAN_IN, 210.0), at(FAN_IN, 270.0)]
        tm.island()
        tm.poly([((*kerb_at(210.0, 1), TOP), (0.0, 0.0)), ((*kerb_at(270.0, 1), TOP), (ARC, 0.0)),
                 ((*ring[1], TOP), (ARC / 2 + FAN_IN * math.radians(30), FLAG_W)),
                 ((*ring[0], TOP), (ARC / 2 - FAN_IN * math.radians(30), FLAG_W))])
    else:
        ring = fan(tm, fan_row, segments)

    def out_of(p):
        """(along the threshold toward side A, distance from the tile's centre along the bisector)."""
        return p[0] * S60 - p[1] * C60, p[0] * C60 + p[1] * S60

    def court(p):
        t, r = out_of(p)
        return (*p, TOP), laid_court(t, r)

    def edging(p):
        t, r = out_of(p)
        return (*p, TOP), (2 * TILE_M + t - 2.80, 2 * FLAG_W + r - FRONT_IN)
    in_a, in_b = (TURN_IN, Y1), side_b((-TURN_IN, Y1))
    out_a, out_b = (TURN_OUT, Y2), side_b((-TURN_OUT, Y2))
    # Counter-clockwise: in from A along its flags, round the fan to B, out along B's flags, back along the front.
    tm.island()
    rim = [in_a, in_b, *(side_b((x, Y1)) for x in b_on), *ring, *((x, Y1) for x in a_on)]
    if lod == 0:  # a joint along the cut stones, as the wedges have
        rim = seam_band(tm, rim)
    if lod == 2:
        tm.poly([court(p) for p in rim])
    else:  # round a middle point: the fan leaves the flags' line so slowly that ears there are slivers
        mid = court((6.9 * C60, 6.9 * S60))
        for p, q in zip(rim, rim[1:] + rim[:1]):
            tm.poly([mid, court(p), court(q)])
    tm.island()
    tm.poly([edging(p) for p in (out_a, out_b, side_b((-TURN_OUT, Y1)), in_b, in_a, (TURN_OUT, Y1))])
    tm.island()
    ts.wall(tm, [out_a, out_b], [2 * TILE_M, 2 * TILE_M + math.dist(out_a, out_b)])
    tm.weld()
    return tm


def pavement(lod, segments, rows, count=0):
    one = corner(lod, segments, rows)
    print(f"town junction: LOD{lod} corner {len(one.tris)} triangles")
    one.refine(count)
    out = Tris()
    for k in range(3):
        out.add(one, lambda p, k=k: turn(p, 120.0 * k))
    return out


# --- checks ------------------------------------------------------------------------------------------
def arm_distance(x, y):
    """Distance from the nearest arm's centre line (a ray from the centre)."""
    best = math.hypot(x, y)
    for k in range(3):
        p = turn((x, y), -120.0 * k)
        if p[0] >= 0:
            best = min(best, abs(p[1]))
    return best


def on_paving(x, y):
    """Whether the contract paves (x, y): the strips with their rounded ends, the corners and the forecourts."""
    for k in range(3):
        p = turn((x, y), -120.0 * k)
        if p[1] < 0 or p[1] * C60 > p[0] * S60 and turn(p, -120.0)[1] > 0:
            continue
        q = p if p[0] * S60 - p[1] * C60 >= 0 else (p[0] * -C60 + p[1] * S60, p[0] * S60 + p[1] * C60)
        # q: the corner folded onto side A.
        if q[1] < 0 or q[0] * S60 - q[1] * C60 < -1e-9:
            continue
        kerb = q[1] > Y0 if q[0] >= F[0] else math.dist(q, F) < FAN_R
        strip = q[1] < Y2 and q[0] < ts.END_X and not (q[0] > ts.CX and q[1] > ts.CY and math.dist(q, (ts.CX, ts.CY)) > ts.R)
        if kerb and (strip or q[0] * C60 + q[1] * S60 < THRESHOLD_R):
            return True
    return False


def check_cover(o, lod, segments):
    """The paving's tops lie once over every paved point and over no other, all at TOP. Points within the chord
    sag of the kerb and the ends' arcs are left out."""
    sag = FAN_R * (1 - math.cos(math.radians(30.0 / segments))) + 0.02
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
    print(f"town junction: LOD{lod} paves every point once ({done} points)")


def check_symmetry(o):
    pts = {tuple(round(c, 3) for c in v.co) for v in o.data.vertices}
    for v in o.data.vertices:
        p = turn(tuple(v.co), 120.0)
        assert any((round(p[0] + a, 3), round(p[1] + b, 3), round(p[2], 3)) in pts
                   for a in (0, .0005, -.0005) for b in (0, .0005, -.0005)), (o.name, p)


def check_kerb(pave, bed, segments):
    """Every point of the kerb's back on the road lies on the paving's outline, and no paving lies in front of it."""
    want = {(round(p[0], 4), round(p[1], 4)) for k in range(3) for s in range(segments + 1)
            for p in [turn(at(FAN_R, 210.0 + 60.0 * s / segments), 120.0 * k)]}
    for name, o in (("road", bed), ("paving", pave)):
        have = [v.co for v in o.data.vertices if abs(v.co.z - TOP) < 1e-5]
        worst = max(min(math.hypot(x - c.x, y - c.y) for c in have) for x, y in want)
        assert worst < 2e-4, (name, worst)


def ends_match(o, lod):
    """Each arm's ends hold the street's outline points, top and foot, and nothing else past CX; and with the
    street's overlay turned onto the arm, the plain run carries on over 3000 points."""
    want = {(x, sy * y, z) for x, y in ((ts.END_X, Y0), *ts.ARC) for sy in (1, -1)
            for z in (TOP, ts.FOOT)}
    worst = 0.0
    for k in range(3):
        me = o.data.copy()
        me.transform(Matrix.Rotation(math.radians(-120.0 * k), 4, "Z"))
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
    print(f"town junction: LOD{lod} arm ends are the street's to {worst * 1e6:.2f} um")


def write_masks(path, size, road_ao=None):
    """The road's masks as road_junction_center has them, and the paving's rows as `_town_street.write_masks`. The
    road reaches down to v = 0.266 here, so the paving's rows end at v = 0.255."""
    c = (np.arange(size) + 0.5) / size
    us, vs = np.meshgrid(c, c)
    span = 2 * hexgeo.HEX_R
    wet = np.where(rb.inside(rb.junction_footprint(), us * span - hexgeo.HEX_R, vs * span - hexgeo.HEX_R), ts.WET, 0.7)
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
def build(piece, generator, tris0, segments):
    out, skip = ts.out_dir(), os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    root = scene.empty(piece)
    mats = {_road.ASPHALT: materials.pbr_material(_road.ASPHALT, materials.srgb("#3a3a3c"), 0.75),
            _road.VERGE_SLOT: materials.pbr_material(_road.VERGE_SLOT, materials.srgb("#4f7d32"), 0.9),
            _road.KERB: materials.pbr_material(_road.KERB, (*_road.KERB_COLOR, 1.0), 0.85),
            _road.PAINT: materials.pbr_material(_road.PAINT, materials.srgb("#e6e2d6"), 0.6),
            ts.PAVING: ts.paving_material()}
    rows = order_ranks(segments)
    choose_court()
    beds, parts = [], []
    for i, n in enumerate(segments):
        name = f"{piece}_lod{i}"
        bed = rb.junction_mesh(n).obj(f"{name}_bed", mats, weld=True)
        pt = rb.junction_paint(n).obj(f"{name}_paint", mats)
        for o in (bed, pt):
            uv.planar_cap_uv(o)
        road = geom.tri_count(bed) + geom.tri_count(pt)
        pave = pavement(i, n, rows, (tris0 - road) // 3 if i == 0 else 0).obj(f"{name}_pave", mats[ts.PAVING])
        print(f"{name}: road {road}, paving {geom.tri_count(pave)}")
        ts.check_mesh(pave)
        check_cover(pave, i, n)
        check_kerb(pave, bed, n)
        check_symmetry(pave)
        ends_match(pave, i)
        beds.append(bed)
        parts.append((bed, pt, pave))
    bpy.context.view_layer.update()
    density = uv.measure_texel_density(parts[0][2], 1024 * ts.UV_TILES)
    signature = bake.receiver_signature([beds[0]])
    size = _road.MASK_SIZE
    ao = None
    if not skip:
        # The road alone, as road_junction_center bakes it: the edge pieces go on with the same shade.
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
    errs = [e for o in lods for e in rb.joint_section_errors(o, (0, 2, 4))]
    assert not errs, "\n".join(errs)
    budgets.check(tris, "center", piece)
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    lamps = [turn((LAMP_X, sy * 3.62), 120.0 * k) for k in range(3) for sy in (1, -1)]
    for n, (x, y) in enumerate(lamps):
        export.add_socket(f"anchor-prop-{n}", (x, y, TOP), root, kind="lamp", radius=0.18)
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                           channels={"masks": {"size": size, "colorspace": "linear"}},
                           texelDensityPxPerM=density, profile=[list(p) for p in _road.PROFILE],
                           lanes=[0, 2, 4], pavement=ts.measures(),
                           junction={"mouthM": rb.MOUTH, "filletRadiusM": rb.RHO_F, "wallR": WALL_R,
                                     "thresholdR": THRESHOLD_R, "edgingTurnsAt": [TURN_IN, TURN_OUT],
                                     "fanCentre": list(F), "fanRadii": [FAN_R, FAN_IN]}, skipped=skip)
