"""The wide town bend: road_bend_120_center's road (`_road_bend.py`, unchanged) with a pavement on both sides.
Contract: docs/kit/town-contract.md, "Bends". Paving, arm ends and masks: _town_street.py; corners: _town_junction.py.

Frame. Blender. Each strip is built with its side A on the arm along +x, at y > 0, and its side B on the other arm:
the street's -x end turned by `b_turn`, never A mirrored, which is what the overlay continues. The outside strip is
built in place (B on edge 2, turned +60 degrees). The inside strip is built as a junction's corner is (B turned -60)
and then turned by -120 degrees, which brings its A onto edge 2. C is the road's arc centre in either frame.

Paving. From RUN out an arm holds the street's plain run and rounded end (`_town_street.end`). Between the two runs
one row of shuffled ranks follows the kerb, a rank's sides square to the road. On the arc a rank keeps its flags' size
along its longer side (the kerb inside, the back outside) and is cut on one side, where a STRIP-wide band carries its
own joint. A rank lies across each joint of the road with the arms (6 m from the tile's centre): no paving vertex but
the kerb's own may lie on that line.

Forecourts. The paving's outer side is a chain of straight lines (`Strip.lines`): the arms' sides and, between them,
the fronts of the thresholds. Outside, three buildings turn STEP degrees apart round C, SETBACK behind the pavement so
that the stones between its curve and their straight fronts keep a depth, and a line TAPER degrees to the arm closes each end. Each
building's forecourt is laid in courses square to it. The edging runs along the whole chain."""
import math
import os
import random

import bpy
import numpy as np
from mathutils import Matrix

from lib import bake, budgets, collider, export, geom, materials, scene, uv

import _road
import _road_bend as rb
import _town_junction as tj
import _town_street as ts
from _town_junction import STRIP, laid, turn
from _town_paving import EDGING_W, FLAG_W, TILE_M, ranks

Y0, Y1, Y2, TOP, RUN = ts.Y0, ts.Y1, ts.Y2, ts.TOP, ts.RUN
EDGE = 2
RHO, _, C = rb.bend_geometry(EDGE)
JOINT = rb.JOINT
M = RUN - JOINT  # a strip's shuffled ranks on each arm
ARC = math.radians(60.0)
SETBACK, STEP = 0.35, 25.0
FRONT_R = RHO + Y2 + SETBACK  # the outside thresholds' fronts, from C
FRONT_HALF = 2.85  # the outer fronts' half width: the shop's threshold and a hand's breadth
TAPER = 18.0  # degrees to the arm, of the line that closes each end of the outer fronts
INSIDE_FRONT = tj.THRESHOLD_R  # the inside threshold's front, from the tile's centre
THRESHOLD, GAP = 0.35, 0.005  # a building's wall behind its threshold's front, and that front behind the paving
LAMP_X, LAMP_D = (9.0, 11.0), 3.62  # inside, outside: along an arm; from the road's centre line
CLEAR = 0.07  # no joint nearer than this to a corner of the paving


def unit(deg):
    return (math.cos(math.radians(deg)), math.sin(math.radians(deg)))


def meet(p, q):
    """Where two lines ((nx, ny), c) cross."""
    ((a, b), c), ((d, e), f) = p, q
    det = a * e - b * d
    return ((c * e - b * f) / det, (a * f - c * d) / det)


class Strip:
    def __init__(self, outside):
        s = 1 if outside else -1
        self.outside, self.b_turn, self.home = outside, 60.0 * s, 0.0 if outside else -120.0
        self.c = (C[0], C[1] * s)
        self.r = {"kerb": RHO + s * Y0, "back": RHO + s * Y1}
        self.long = "back" if outside else "kerb"
        self.length = self.whole(self.long)
        b = ((unit(90.0 + self.b_turn)), Y2)
        if outside:
            fronts = []
            for th in (120.0 - STEP, 120.0, 120.0 + STEP):
                n = unit(th)
                fronts.append((n, self.c[0] * n[0] + self.c[1] * n[1] + FRONT_R))

            def closing(line, side, deg):
                (nx, ny), c = line
                m = self.c[0] * ny - self.c[1] * nx + side * FRONT_HALF
                p, n = (c * nx + m * ny, c * ny - m * nx), unit(deg)
                return n, p[0] * n[0] + p[1] * n[1]
            self.lines = [((0.0, 1.0), Y2), closing(fronts[0], 1, 90.0 - TAPER), *fronts, closing(fronts[2], -1, 150.0 + TAPER), b]
            self.fronts, self.courts = (2, 3, 4), ((1, 2), (3,), (4, 5))
            self.splits = [M + self.r["back"] * math.radians(30.0 + k * STEP / 2) for k in (-1, 1)]
        else:
            self.lines = [((0.0, 1.0), Y2), (unit(60.0), INSIDE_FRONT), b]
            self.fronts, self.courts, self.splits = (1,), ((1,),), []
        inner = [(n, c - EDGING_W) for n, c in self.lines]
        self.outer = [meet(p, q) for p, q in zip(self.lines, self.lines[1:])]
        self.inner = [meet(p, q) for p, q in zip(inner, inner[1:])]
        # Along an arm: where the edging's inner and outer lines leave it, the same at both.
        self.turn_in, self.turn_out = self.inner[0][0], self.outer[0][0]
        for pts, x in ((self.inner, self.turn_in), (self.outer, self.turn_out)):
            assert math.dist(pts[-1], self.b((-x, pts[0][1]))) < 1e-9 and JOINT + 0.2 < x < RUN
        on = [self.turn_in, self.turn_out]
        self.extras = sorted([*self.splits, *(e for x in on for e in (RUN - x, self.whole("back") - RUN + x))])

    def b(self, p):
        """A point of side B from the street's frame (x < 0, y > 0)."""
        return turn(p, self.b_turn)

    def whole(self, side):
        return 2 * M + self.r[side] * ARC

    def own(self, side, s):
        """The length along `side`, from B to A, of the point square to `s` on the longer side."""
        a = self.r[self.long] * ARC
        return s + (self.r[side] * ARC / a - 1) * min(max(s - M, 0.0), a)

    def at(self, side, s, segments):
        """The point `s` along the kerb or along the flags' back; the road's kerb has `segments` chords."""
        r, y = self.r[side], Y0 if side == "kerb" else Y1
        if s <= M:
            return self.b((s - RUN, y))
        if s >= M + r * ARC:
            return (s - M - r * ARC + JOINT, y)
        a = math.degrees((s - M) / r)
        if side == "kerb":
            step = 60.0 / segments
            mid = (min(int(a / step + 1e-9), segments - 1) + 0.5) * step
            r *= math.cos(math.radians(step / 2)) / math.cos(math.radians(a - mid))
        d = unit(150.0 - a if self.outside else 210.0 + a)
        return (self.c[0] + r * d[0], self.c[1] + r * d[1])

    def kerb_points(self, segments):
        return [M + self.r["kerb"] * ARC * k / segments for k in range(segments + 1)]


class Tris(tj.Tris):
    @staticmethod
    def area(t):
        """`_town_street.Tris.area`, and no more than the triangle's area seen from above: the kerb is hollow on the
        ground but straight on the set, so winding on the set alone lets a triangle cross the road."""
        (ax, ay, _), (bx, by, _), (cx, cy, _) = (p[0] for p in t)
        return min(ts.Tris.area(t), ((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)) / 2)

    def refine(self, count):
        """`_town_street.Tris.refine` for this piece's four ends: the longest edge is split until there are `count`
        triangles. The ends the overlay meets stay whole, and no split lands on a joint of the road."""
        ends = [(ts.END_X, Y0), *ts.ARC]
        seam = {tuple(round(c, 4) for c in turn((x, sy * y), -60.0 * k)) for x, y in ends for sy in (1, -1) for k in (0, EDGE)}

        def key(p):
            return tuple(round(c, 6) for c in p[0])

        def fixed(p, q):
            return all(any(math.dist(e[:2], s) < 2e-4 for s in seam) for e in (p, q))

        def edges_of(c):
            return [tuple(sorted((key(c[e]), key(c[(e + 1) % 3])))) for e in range(3)]
        on, tris, free = {}, {}, {}
        for i, (c, isl) in enumerate(self.tris):
            tris[i] = (c, isl)
            for e, k in enumerate(edges_of(c)):
                on.setdefault(k, set()).add((i, e))
        n = len(self.tris)

        def length(k):
            return round(math.dist(*k), 4)

        def split_at(k):
            return next((f for f in (0.5, 0.48, 0.46) if joint_gap([a + (b - a) * f for a, b in zip(*k)]) > 0.003), None)

        def halves(i, e, k):
            """The two triangles that splitting edge `e` (key `k`) of triangle `i` gives."""
            c = tris[i][0]
            p, q, r = c[e], c[(e + 1) % 3], c[(e + 2) % 3]
            a, b = (p, q) if key(p) == k[0] else (q, p)  # one order, so both triangles get the same bits
            m = tuple(tuple(x + (y - x) * split_at(k) for x, y in zip(a[j], b[j])) for j in (0, 1))
            return (p, m, r), (m, q, r)

        def height(t):
            return 2 * ts.Tris.area(t) / max(math.dist(t[x][0], t[x - 1][0]) for x in range(3))

        def is_free(k):
            if k not in free:
                free[k] = not fixed(*k) and split_at(k) is not None
            return free[k] and all(abs(height(t)) > 0.03 for i, e in on[k] for t in halves(i, e, k))
        while len(tris) < count:
            longest = {i: max(length(k) for k in edges_of(c)) for i, (c, _) in tris.items()}
            k = max((k for k, v in on.items() if v and is_free(k) and all(length(k) >= longest[i] for i, _ in v)),
                    key=lambda k: (length(k), k))
            for i, e, new in [(i, e, halves(i, e, k)) for i, e in on[k]]:
                c, isl = tris.pop(i)
                for j, old in enumerate(edges_of(c)):
                    on[old].discard((i, j))
                for t in new:
                    tris[n] = (t, isl)
                    for j, kk in enumerate(edges_of(t)):
                        on.setdefault(kk, set()).add((n, j))
                    n += 1
        self.tris = [tris[i] for i in sorted(tris)]
        self.weld()


def joint_gap(p):
    """Distance from the nearer joint plane of the road (6 m along an arm)."""
    return min(abs(turn(p, 60.0 * k)[0] - JOINT) for k in (0, EDGE))


# --- the ranks ---------------------------------------------------------------------------------------
def order_ranks(strip, segments, count, seed):
    """`count` ranks (strip, u, width, turned) from B's plain run to A's, repeats as far apart as they come, fitted to
    the length (under 1 %), with no joint or cut close to a corner of the paving or a point of the kerb."""
    base = [(s, u, w) for s in (0, 1) for u, w, _ in ranks(s)]
    rng = random.Random(seed)
    best = None
    marks = {"back": strip.extras, "kerb": [p for n in segments[:2] for p in strip.kerb_points(n)]}
    near = {"back": CLEAR, "kerb": 0.012}
    tangents = {s: (M, M + strip.r[s] * ARC) for s in marks}
    lead, tail = [(1, *ranks(1)[i][:2]) for i in (0, 1, 2)], [(0, *ranks(0)[i][:2]) for i in (3, 4, 5)]
    for _ in range(60000):
        row = lead[:]
        while len(row) < count + 3:
            row.append(rng.choice([x for x in base if x not in row[-7:]]))
        row = row[3:]
        k = strip.length / sum(r[2] for r in row)
        if abs(k - 1) > 0.01:
            continue
        whole = lead + row + tail
        last, gap = {}, 99
        for i, r in enumerate(whole):
            gap = min(gap, i - last.get(r, -99))
            last[r] = i
        if best is not None and gap <= best[0]:
            continue
        s, ok = 0.0, True
        for r in row[:-1]:
            s += r[2] * k
            for side in marks:
                e = strip.own(side, s)
                for x in (e, e - STRIP):
                    ok = ok and all(abs(x - m) > near[side] for m in marks[side]) and all(abs(x - t) > CLEAR for t in tangents[side])
            if not ok:
                break
        if ok:
            best = (gap, row)
    seen, out = {}, []
    for r in best[1]:
        seen[r] = seen.get(r, rng.randrange(2)) + 1
        out.append((*r, seen[r] % 2 == 0))
    print(f"town bend: {count} ranks {'outside' if strip.outside else 'inside'}, a repeat no nearer than {best[0]}, "
          f"fitted {strip.length / sum(r[2] for r in out) - 1:+.4f}")
    return out


def lay_ranks(tm, strip, row, segments, joints):
    """The ranks between the plain runs, and the points along the flags' back as lengths from B to A. `joints`: a cut rank
    carries its own joint along the cut (LOD0; the band is under a pixel from LOD1's distance on)."""
    k = strip.length / sum(r[2] for r in row)
    points = {"kerb": strip.kerb_points(segments), "back": strip.extras}
    back, s0 = [0.0], 0.0
    for i, rank in enumerate(row):
        s1 = strip.length if i == len(row) - 1 else s0 + rank[2] * k
        a, b = ({side: strip.own(side, s) for side in points} for s in (s0, s1))

        def piece(lo, hi, u):
            """Between the lengths lo[side] and hi[side], `u` giving the set's u there."""
            def run(side, v):
                e = [lo[side], *(p for p in points[side] if lo[side] + 1e-6 < p < hi[side] - 1e-6), hi[side]]
                return [((*strip.at(side, x, segments), TOP), laid(rank, (u(side, x), v))) for x in e]
            tm.island()
            tm.poly(run("kerb", 0.0) + run("back", FLAG_W)[::-1])
        if s1 <= M or s0 >= strip.length - M:
            piece(a, b, lambda side, x: (x - a[side]) / k)
        elif not joints:
            piece(a, b, lambda side, x: (x - a[side]) * rank[2] / (b[strip.long] - a[strip.long]))
        else:
            cut = {side: b[side] - STRIP for side in b}
            piece(a, cut, lambda side, x: (x - a[side]) * (rank[2] - STRIP) / (b[strip.long] - a[strip.long] - STRIP))
            piece(cut, b, lambda side, x: rank[2] - b[side] + x)
            back.append(cut["back"])
        back.append(b["back"])
        s0 = s1
    return sorted([*back, *strip.extras])


# --- the forecourts ----------------------------------------------------------------------------------
class Court:
    """A forecourt's course on the set: square to the front line, v from the edging back to the flags."""

    def __init__(self, line, outline):
        self.n, self.c = line[0], line[1] - EDGING_W
        t = [self.local(p)[0] for p in outline]
        self.mid = (min(t) + max(t)) / 2
        self.choose(outline)

    def local(self, p):
        return p[0] * self.n[1] - p[1] * self.n[0], p[0] * self.n[0] + p[1] * self.n[1]

    def choose(self, outline):
        """Of all places on the set, (strip, half turn, shift along u), the one whose smallest cut stone is the
        largest, measured on a 1 cm grid."""
        poly = [(t - self.mid, self.c - r) for t, r in map(self.local, outline)]
        lo, hi = np.min(poly, axis=0), np.max(poly, axis=0)
        assert lo[1] > -1e-6 and hi[1] < FLAG_W, (lo, hi)
        t, d = (a.ravel() for a in np.meshgrid(np.arange(lo[0], hi[0], 0.01) + 0.005, np.arange(lo[1], hi[1], 0.01) + 0.005))
        keep = rb.inside(poly, t, d)
        t, d = t[keep], d[keep]
        best = None
        for s in (0, 1):
            rows = ranks(s)
            ends = np.array([u + w for u, w, _ in rows])
            cuts = np.array([np.cumsum(f)[:2] if len(f) == 3 else (f[0], 9.0) for _, _, f in rows])
            for half in (False, True):
                for i in range(200):
                    shift = TILE_M * i / 200
                    u, v = shift - t, d
                    if half:
                        u, v = TILE_M - u, FLAG_W - v
                    turns = np.floor(u / TILE_M)
                    u = u - turns * TILE_M
                    rank = np.minimum(np.searchsorted(ends, u), len(rows) - 1)
                    stone = (v > cuts[rank, 0]).astype(int) + (v > cuts[rank, 1])
                    ids = ((turns - turns.min()) * 18 + rank * 3 + stone).astype(int)
                    area = np.bincount(ids)
                    low = area[area > 0].min() * 1e-4
                    if best is None or low > best[0]:
                        best = (low, s, half, shift)
        print(f"town bend: forecourt course {best[1:]}, smallest cut stone {best[0]:.4f} m2")
        self.strip, self.half, self.shift = best[1:]

    def __call__(self, p):
        t, r = self.local(p)
        u, v = self.shift - (t - self.mid), self.c - r
        if self.half:
            u, v = TILE_M - u, FLAG_W - v
        return (*p, TOP), (u + 3 * TILE_M, v + self.strip * FLAG_W)


def seam_band(tm, rim, fronts):
    """`_town_junction.seam_band` with `fronts` first sides left without a band."""
    lines = []
    for i, (p, q) in enumerate(zip(rim, rim[1:] + rim[:1])):
        d = math.dist(p, q)
        n = ((p[1] - q[1]) / d, (q[0] - p[0]) / d)
        lines.append((n, n[0] * p[0] + n[1] * p[1] + (STRIP if i >= fronts else 0.0)))
    inner = []
    for i in range(len(rim)):
        (a, b), (d, e) = lines[i - 1][0], lines[i][0]
        off = STRIP if i >= fronts else 0.0
        inner.append(meet(lines[i - 1], lines[i]) if abs(a * e - b * d) > 1e-6 else (rim[i][0] + d * off, rim[i][1] + e * off))
    tm.island()
    run = 0.0
    for i in range(fronts, len(rim)):
        p, q, r, o = rim[i], rim[(i + 1) % len(rim)], inner[(i + 1) % len(rim)], inner[i]
        d = math.dist(p, q)
        k = [((x[0] - p[0]) * (q[0] - p[0]) + (x[1] - p[1]) * (q[1] - p[1])) / d for x in (o, r)]
        tm.poly([((*p, TOP), (run, FLAG_W)), ((*q, TOP), (run + d, FLAG_W)),
                 ((*r, TOP), (run + k[1], FLAG_W + STRIP)), ((*o, TOP), (run + k[0], FLAG_W + STRIP))])
        run += d
    return inner


def divided(p, q, step):
    """Points from p up to q, not q, about `step` apart."""
    n = max(1, round(math.dist(p, q) / step))
    return [tuple(a + (b - a) * i / n for a, b in zip(p, q)) for i in range(n)]


def lay_fronts(tm, strip, back, lod, segments, courts):
    """Everything between the arms' turns: forecourts, the edging along the fronts and the wall under it."""
    step = (0.7, 2.4, 99.0)[lod]
    line = {i: divided(strip.inner[i - 1], strip.inner[i], step) for i in range(1, len(strip.lines) - 1)}
    ends = [strip.whole("back") - RUN + strip.turn_in, *strip.splits[::-1], RUN - strip.turn_in]
    for n, (used, hi, lo) in enumerate(zip(strip.courts, ends, ends[1:])):
        front = [p for i in used for p in line[i]]
        rim = [*front, strip.inner[used[-1]], *(strip.at("back", e, segments) for e in back if lo + 1e-6 < e < hi - 1e-6)]
        if lo in strip.splits:
            rim.insert(len(front) + 1, strip.at("back", lo, segments))
        if hi in strip.splits:
            rim.append(strip.at("back", hi, segments))
        if n not in courts:
            courts[n] = Court(strip.lines[used[len(used) // 2] if n == 0 else used[0]], rim)
        if lod == 0:
            rim = seam_band(tm, rim, len(front))
            line[used[0]].insert(1, rim[0])  # the band's ends lie on the front line
            line[used[-1]].append(rim[len(front)])
        tm.island()
        tm.poly([courts[n](p) for p in rim])
    u = TILE_M
    for i, pts in line.items():
        (n, c), a, b = strip.lines[i], strip.outer[i - 1], strip.outer[i]

        def edging(p, u=u):
            along = (a[0] - p[0]) * n[1] - (a[1] - p[1]) * n[0]
            return (*p, TOP), (u - along, 2 * FLAG_W + EDGING_W + p[0] * n[0] + p[1] * n[1] - c)
        out = [a]
        if lod == 0:  # square across from the inner line's points
            across = [tuple(q + EDGING_W * d for q, d in zip(p, n)) for p in pts[1:]]
            out += [p for p in across if min(math.dist(p, a), math.dist(p, b)) > 0.15]
        first = [(strip.turn_out, Y1)] if i == 1 else []
        last = [strip.b((-strip.turn_out, Y1))] if i == len(line) else []
        tm.island()
        tm.poly([edging(p) for p in [*out, b, *last, strip.inner[i], *pts[::-1], *first]])
        tm.island()
        ts.wall(tm, [*out, b], [u + math.dist(a, p) for p in (*out, b)])
        u += math.dist(a, b)


# --- a strip -----------------------------------------------------------------------------------------
def arm(strip, sx, back, lod):
    """An arm's edging and rounded end in the street's frame toward sx, from where the edging turns off."""
    tm = Tris()
    if lod == 2:
        ts.end(tm, sx, strip.turn_out)
        return tm

    def e(x, y):
        return ts.top(x, y, sx, "edging")
    ts.end(tm, sx, RUN, (10.55, 11.2, ts.CX))
    xs = [x - RUN for x in back if x < RUN - strip.turn_out + 1e-6] if sx < 0 else \
        [x - strip.whole("back") + RUN for x in back if x > strip.whole("back") - RUN + strip.turn_out - 1e-6]
    outer = xs if lod == 0 else [xs[0], xs[-1]]
    tm.island()
    if lod == 0:
        for p, q in zip(xs, xs[1:]):
            tm.poly([e(p, Y1), e(q, Y1), e(q, Y2), e(p, Y2)])
    else:
        tm.poly([*(e(x, Y1) for x in xs), *(e(x, Y2) for x in outer[::-1])])
    tm.island()
    ts.wall(tm, [(x, Y2) for x in outer[::-1]], [4 * TILE_M - x for x in outer[::-1]])
    return tm


def coarse_ranks(tm, strip, segments):
    """LOD2's flags between the arms' turns, in three plain runs: the ranks are under a pixel at its distance."""
    whole = {s: strip.whole(s) for s in strip.r}
    off = 0.12  # the runs' back corners stay off the road's joints
    for sx in (-1, 1):
        def f(x, y, sx=sx):
            p, t = ts.top(sx * x, y, sx, "flags")
            return (*(strip.b(p[:2]) if sx < 0 else p[:2]), TOP), t
        ring = [f(JOINT, Y0), f(strip.turn_out, Y0), f(strip.turn_out, Y1), f(strip.turn_in, Y1), f(JOINT + off, Y1)]
        tm.island()
        tm.poly(ring if sx > 0 else ring[::-1])
    back = [M - off, *(strip.splits or [whole["back"] / 2]), whole["back"] - M + off]
    tm.island()
    tm.poly([*(((*strip.at("kerb", s, segments), TOP), (4 * TILE_M + s - whole["kerb"] / 2, 0.0)) for s in strip.kerb_points(segments)),
             *(((*strip.at("back", s, segments), TOP), (4 * TILE_M + s - whole["back"] / 2, FLAG_W)) for s in back[::-1])])
    return back


def lay(strip, lod, segments, row, courts):
    tm = Tris()
    back = coarse_ranks(tm, strip, segments) if lod == 2 else lay_ranks(tm, strip, row, segments, lod == 0)
    tm.add(arm(strip, 1, back, lod))
    tm.add(arm(strip, -1, back, lod), strip.b)
    lay_fronts(tm, strip, back, lod, segments, courts)
    return tm


STRIPS = (Strip(True), Strip(False))
RANKS = ((37, 20261227), (23, 20261228))


def pavement(lod, segments, rows, courts, count=0):
    out = Tris()
    for i, strip in enumerate(STRIPS):
        out.add(lay(strip, lod, segments, rows[i], courts[i]), lambda p, d=strip.home: turn(p, d))
    out.weld()
    print(f"town bend: LOD{lod} paving {len(out.tris)} triangles before refining")
    out.refine(count)
    return out


# --- checks ------------------------------------------------------------------------------------------
def lateral(x, y):
    """(distance from the road's centre line, outside positive; length along the nearer arm, 0 on the arc)."""
    for k in (0, EDGE):
        px, py = turn((x, y), 60.0 * k)
        if px >= JOINT:
            return (py if k == 0 else -py), px
    return math.dist((x, y), C) - RHO, 0.0


def on_paving(x, y):
    """Whether the contract paves (x, y)."""
    q, a = lateral(x, y)
    if abs(q) < Y0 or abs(turn((x, y), 60.0)[0]) > 14 and a == 0.0 and abs(q) > Y2:
        return False
    if abs(q) < Y2 and a < ts.END_X and not (a > ts.CX and abs(q) > ts.CY and math.dist((a, abs(q)), (ts.CX, ts.CY)) > ts.R):
        return True
    strip = STRIPS[0 if q > 0 else 1]
    p = turn((x, y), -strip.home)
    if a > strip.turn_out:
        return False
    return all(p[0] * n[0] + p[1] * n[1] < c for n, c in strip.lines[1:-1])


def check_cover(o, lod, segments):
    """The paving's tops lie once over every paved point and over no other, all at TOP. Points within the chord sag of
    the kerb, or within 2 cm of any other edge, are left out."""
    rng = random.Random(11)
    pts, want = [], []
    sag = {q: r * (1 - math.cos(math.radians(30.0 / segments))) + 0.02 for q, r in ((1, RHO + Y0), (-1, RHO - Y0))}
    while len(pts) < 12000:
        x, y = rng.uniform(-13.9, 13.9), rng.uniform(-13.9, 13.9)
        q, _ = lateral(x, y)
        if -sag[1 if q > 0 else -1] < abs(q) - Y0 < sag[1 if q > 0 else -1]:
            continue
        near = {on_paving(x + dx * 0.02, y + dy * 0.02) for dx, dy in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1),
                                                                    (.7, .7), (-.7, .7), (.7, -.7), (-.7, -.7))}
        if len(near) == 1:
            pts.append((x, y))
            want.append(near.pop())
    pts, got = np.array(pts), np.zeros(len(pts), int)
    for p in o.data.polygons:
        assert p.normal.z > -0.5, (o.name, "a top faces down", tuple(p.center))
        if p.normal.z < 0.5:
            continue
        a, b, c = (np.array(o.data.vertices[i].co[:2]) for i in p.vertices)
        side = [(q[0] - p[0]) * (pts[:, 1] - p[1]) - (q[1] - p[1]) * (pts[:, 0] - p[0]) for p, q in ((a, b), (b, c), (c, a))]
        got += np.all(np.array(side) > 0, axis=0)
        assert max(abs(o.data.vertices[i].co.z - TOP) for i in p.vertices) < 1e-6
    bad = np.nonzero(got != np.array(want))[0]
    assert not len(bad), (o.name, len(bad), [(tuple(pts[i].round(3)), int(got[i]), want[i]) for i in bad[:8]])
    print(f"town bend: LOD{lod} paves every point once ({sum(want)} on, {len(want) - sum(want)} off)")


def check_closed(o):
    """Every edge of the paving has a face on both sides, but for the kerb's back, the walls' feet and the walls'
    upright ends at the kerb: no T-junction and no gap between two of its parts."""
    count = {}
    me = o.data
    for p in me.polygons:
        for e in p.edge_keys:
            count[e] = count.get(e, 0) + 1
    for e, n in count.items():
        a, b = (me.vertices[i].co for i in e)
        foot = max(a.z, b.z) < ts.FOOT + 1e-4
        kerb = max(abs(abs(lateral(p.x, p.y)[0]) - Y0) for p in (a, b)) < 0.55
        assert n == 2 or n == 1 and (foot or kerb), (o.name, n, tuple(a), tuple(b))


def check_kerb(pave, bed, segments):
    """Every point of the back of the road's kerb is a point of the paving's outline."""
    want = [turn(s.at("kerb", e, segments), s.home) for s in STRIPS for e in s.kerb_points(segments)]
    for name, o in (("road", bed), ("paving", pave)):
        have = [v.co for v in o.data.vertices if abs(v.co.z - TOP) < 1e-5]
        worst = max(min(math.hypot(x - c.x, y - c.y) for c in have) for x, y in want)
        assert worst < 1e-4, (name, worst)


def ends_match(o, lod):
    """Each arm's ends hold the street's outline points, top and foot, and nothing else past CX; and with the street's
    overlay turned onto the arm, the plain run carries on over 3000 points."""
    want = [(x, sy * y, z) for x, y in ((ts.END_X, Y0), *ts.ARC) for sy in (1, -1) for z in (TOP, ts.FOOT)]
    worst = 0.0
    for k in (0, EDGE):
        me = o.data.copy()
        me.transform(Matrix.Rotation(math.radians(60.0 * k), 4, "Z"))
        arm_o = scene.link(bpy.data.objects.new("check_arm", me))
        got = [tuple(v.co) for v in me.vertices if v.co.x > ts.CX + 1e-4 and abs(v.co.y) < 5.31
               and (v.co.x > ts.END_X - 1e-4 or math.hypot(v.co.x - ts.CX, abs(v.co.y) - ts.CY) > ts.R - 1e-4)]
        worst = max(worst, *(min(math.dist(w, p) for p in got) for w in want if w[0] > ts.CX + 1e-4),
                    *(min(math.dist(w, p) for w in want) for p in got))
        over = ts.overlay(lod).obj("check_overlay", o.data.materials[0])
        ts.check_join(arm_o, over)
        for x in (arm_o, over):
            bpy.data.objects.remove(x, do_unlink=True)
    assert worst < 1e-4, (o.name, worst)
    print(f"town bend: LOD{lod} arm ends are the street's to {worst * 1e6:.2f} um")


def write_masks(path, size, road_ao=None):
    """`_town_junction.write_masks` with this road's outline: road_bend_120_center's masks, and the paving's rows."""
    keep = rb.junction_footprint
    rb.junction_footprint = lambda: rb.bend_footprint(EDGE)
    try:
        tj.write_masks(path, size, road_ao)
    finally:
        rb.junction_footprint = keep


# --- the piece ---------------------------------------------------------------------------------------
def places():
    """[(front's angle from +x, wall's point)] of the buildings, inside first, then outside from edge 0's side."""
    out = [(-60.0, turn((INSIDE_FRONT + GAP + THRESHOLD, 0.0), -60.0))]
    r = FRONT_R + GAP + THRESHOLD
    for th in (120.0 - STEP, 120.0, 120.0 + STEP):
        d = unit(th)
        out.append((th, (C[0] + r * d[0], C[1] + r * d[1])))
    return out


def lamps():
    """The lamps' feet at the kerb: two inside and two outside on the arms, and two outside in the buildings' gaps."""
    out = [turn((LAMP_X[outside], (1 if outside == (k == 0) else -1) * LAMP_D), -60.0 * k) for outside in (0, 1) for k in (0, EDGE)]
    for th in (120.0 - STEP / 2, 120.0 + STEP / 2):
        d = unit(th)
        out.append((C[0] + (RHO + LAMP_D) * d[0], C[1] + (RHO + LAMP_D) * d[1]))
    return out


def build(piece, generator, tris0, segments):
    out, skip = ts.out_dir(), os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    root = scene.empty(piece)
    mats = {_road.ASPHALT: materials.pbr_material(_road.ASPHALT, materials.srgb("#3a3a3c"), 0.75),
            _road.VERGE_SLOT: materials.pbr_material(_road.VERGE_SLOT, materials.srgb("#4f7d32"), 0.9),
            _road.KERB: materials.pbr_material(_road.KERB, (*_road.KERB_COLOR, 1.0), 0.85),
            _road.PAINT: materials.pbr_material(_road.PAINT, materials.srgb("#e6e2d6"), 0.6),
            ts.PAVING: ts.paving_material()}
    rows = [order_ranks(s, segments, *r) for s, r in zip(STRIPS, RANKS)]
    courts = ({}, {})
    beds, parts = [], []
    for i, n in enumerate(segments):
        name = f"{piece}_lod{i}"
        bed = rb.bend_mesh(EDGE, n).obj(f"{name}_bed", mats, weld=True)
        pt = rb.bend_paint(EDGE, n).obj(f"{name}_paint", mats)
        for o in (bed, pt):
            uv.planar_cap_uv(o)
        # tj.write_masks gives the paving the rows below v = 0.255.
        assert min(d.uv.y for d in bed.data.uv_layers[0].data) > 0.26
        road = geom.tri_count(bed) + geom.tri_count(pt)
        pave = pavement(i, n, rows, courts, tris0 - road if i == 0 else 0).obj(f"{name}_pave", mats[ts.PAVING])
        print(f"{name}: road {road}, paving {geom.tri_count(pave)}")
        ts.check_mesh(pave)
        check_closed(pave)
        check_cover(pave, i, n)
        check_kerb(pave, bed, n)
        ends_match(pave, i)
        beds.append(bed)
        parts.append((bed, pt, pave))
    bpy.context.view_layer.update()
    density = uv.measure_texel_density(parts[0][2], 1024 * ts.UV_TILES)
    signature = bake.receiver_signature([beds[0]])
    size = _road.MASK_SIZE
    ao = None
    if not skip:
        # The road alone, as road_bend_120_center bakes it: the edge pieces go on with the same shade.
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
    errs = [e for o in lods for e in rb.joint_section_errors(o, (0, EDGE))]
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
                           lanes=[0, EDGE], pavement=ts.measures(),
                           bend={"edge": EDGE, "radiusM": RHO, "centre": list(C), "frontR": FRONT_R, "insideFront": INSIDE_FRONT,
                                 "stepDeg": STEP, "edgingTurnsAt": [[s.turn_in, s.turn_out] for s in STRIPS],
                                 "outline": [[list(turn(p, s.home)) for p in s.outer] for s in STRIPS],
                                 "buildings": [[a, *p] for a, p in places()], "lamps": [list(p) for p in lamps()]},
                           skipped=skip)
