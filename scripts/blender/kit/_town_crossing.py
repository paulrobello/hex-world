"""town_crossing_center: the straight town street with a zebra crossing and a dropped kerb on each side.
Contract: docs/kit/town-contract.md, "Crossing". The road's section is `_road.py`'s and the pavements' ends, paving,
edging and masks are `_town_street.py`'s, so the edge pieces and the overlay fit as they fit the street.

Frame. Blender, as `_town_street.py`: the road along x. Everything is built for y > 0 and turned 180 degrees for the
other side, so the piece turned by half a turn is itself.

Dip. `kerb_top` is the kerb's height along the road and `pave_top` the paving's behind it. The paving's ends are flat
flares: the slope from the kerb and the slope along it are one plane each, folded on the line from (DIP1, Y0) to
(DIP0, BACK). So every LOD has the same surface.

Paving. Behind the dropped kerb lie ranks whose own first joint comes about BACK - Y0 from the kerb; each is stretched
along v (up to 16 %) to put that joint on the fold at BACK, and a flare is one rank whose first flag is cut along its
fold. Ranks further out than X0 and X1 are the street's.

Kerb. LOD0 has a joint at the ends and the foot of each ramp and between the dropped stones: a groove 32 mm wide whose
floor takes the asphalt slot. The kerb of the street is plain, and so is this one beyond DIP1.

Paint. Slot `road_paint` with the street's colour times this piece's own albedo: white is the street's paint, chips and
cracks are the asphalt set's own texels over that colour. Three bars have texels of their own; the others are the same
turned. UV0 also reads the masks: the bars and the dashes lie on rows with the road's snow and wetness and AO 1."""
import itertools
import json
import math
import os
import pathlib
import random

import bpy
import numpy as np

from lib import bake, budgets, collider, export, geom, hexgeo, materials, scene, uv

import _road
import _town_street as ts
from _town_paving import FLAG_W, TILE_M, ranks

Y0, Y1, Y2, TOP, RUN = ts.Y0, ts.Y1, ts.Y2, ts.TOP, ts.RUN
DIP0, DIP1, BACK, LOW = 1.9, 2.4, 3.90, 0.10
STRIP = 0.024  # the joint cut along a flare's fold: the width of the set's own
FACE = _road.ROAD_WIDTH / 2
JOINTS = (-DIP1, -DIP0, -0.95, 0.0, 0.95, DIP0, DIP1)  # of the kerb stones
GROOVE, FLOOR, DEPTH = 0.016, 0.005, 0.014  # half widths at the top and the floor
BARS = (0.5, 1.5, 2.5)
BAR_W, BAR_X, LIFT = 0.50, 1.5, _road.PAINT_Z - _road.BED_TOP - _road.CROWN
BEACON = (2.65, 3.62)  # and turned
assert Y0 < BACK < Y1 and abs(LIFT - 0.005) < 1e-9

# The albedo: ATLAS px square, bars at BAR_PX px/m, each at its row. The dashes lie on DASH_V, white far around. The
# masks share UV0, so the paint keeps off the road's rows (its AO is 0 where the bake found no road) and off the
# rows the paving's walls use, from WALL_ROWS up.
ATLAS, BAR_PX, BAR_U = 1024, 320.0, 32
BAR_ROWS = (16, 676, 852)
DASH_V = 0.208
WALL_ROWS = 0.225
PAINT_ROWS = 0.647  # above it the masks belong to the paint; the road's planar UV ends at 0.644
PAINT_COLOR = (0.80, 0.78, 0.70)  # manifest road_paint.color (linear)


def kerb_top(x):
    return LOW + (TOP - LOW) * min(max((abs(x) - DIP0) / (DIP1 - DIP0), 0.0), 1.0)


def pave_top(x, y):
    return min(TOP, kerb_top(x) + (TOP - LOW) * (y - Y0) / (BACK - Y0))


def road_top(t):
    """The road's height t from its axis, between the kerbs."""
    half = [(a, z) for a, z in _road._half() if a <= FACE][:3]
    return float(np.interp(abs(t), [a for a, _ in half], [z for _, z in half]))


# --- the road ----------------------------------------------------------------------------------------
def bed(name, segments, joints):
    """`_road.build` with the dipped kerb: every line of the section carries only the points it needs."""
    half = _road._half()
    index = {n: i for i, n in enumerate(_road.SLOTS)}
    end = _road.CENTER_HALF
    even = [-end + 2 * end * s / segments for s in range(segments + 1)]
    ramp = [-DIP1, -DIP0, DIP0, DIP1]
    kerb = sorted([x for x in even if abs(x) > DIP1 + 0.3] + ramp)

    def grooved(xs, height, recess, drop):
        """A line along x with the joints' points: `recess` into the kerb and `drop` down at a groove's floor."""
        out = [(x, 0.0, height(x), None) for x in xs if all(abs(x - j) > GROOVE + 1e-6 for j in joints)]
        for j in joints:
            out += [(j + s * GROOVE, 0.0, height(j + s * GROOVE), None) for s in (-1, 1)]
            out += [(j + s * FLOOR, recess, height(j + s * FLOOR) - drop, (j, s)) for s in (-1, 1)]
        return sorted(out)
    fall = (half[1][1] - half[2][1]) / (half[2][0] - half[1][0])  # so that the asphalt stays a plane into a groove
    lines, slots = [], []
    for i, (t, z) in enumerate(half):
        top = z == _road.KERB_TOP
        pts = [(x, 0.0, kerb_top(x) if top else z, None) for x in (kerb if top else even)]
        if joints and t == FACE:
            pts = grooved(kerb, kerb_top, DEPTH, DEPTH) if top else grooved(even, lambda x: _road.BED_TOP, DEPTH, DEPTH * fall)
        elif joints and top:  # the kerb's back is whole: the paving behind it has no side of its own
            pts = sorted(pts + [(j + s * GROOVE, 0.0, kerb_top(j + s * GROOVE), None) for j in joints for s in (-1, 1)])
        lines.append([(x, t + d, h, f) for x, d, h, f in pts])
        if top and t == FACE and joints:
            lines.append([(x, Y0 - (0.012 if f else 0.0), h, f) for x, _, h, f in grooved(kerb, kerb_top, 0.0, DEPTH)])
            slots.append(_road.KERB)
        if i + 1 < len(half):
            slots.append(_road.span_slot(t, half[i + 1][0]))
    verts, index_of, faces, mats = [], {}, [], []

    def vert(p, turned):
        p = (-p[0], -p[1], p[2]) if turned else tuple(p[:3])
        k = tuple(round(c, 6) + 0.0 for c in p)
        if k not in index_of:
            index_of[k] = len(verts)
            verts.append(p)
        return index_of[k]
    z_verge = _road.VERGE_TOP + 1e-6
    def over_dip(p, q, top):
        """Whether the edge from p on the kerb's top line to q below it stands above the dip between them."""
        return any(min(p[0], q[0]) + 1e-6 < x < max(p[0], q[0]) - 1e-6 and
                   p[2] + (q[2] - p[2]) * (x - p[0]) / (q[0] - p[0]) > z + 1e-6 for x, _, z, _ in top)
    for a, b, slot in zip(lines, lines[1:], slots):
        i = j = 0
        low = [max(p[2] for p in side) < _road.BED_TOP + 1e-6 for side in (a, b)]
        upright = low[0] != low[1]  # the kerb's face and back

        def bad(p, q, a=a, b=b, low=low, upright=upright):
            return upright and (over_dip(q, p, b) if low[0] else over_dip(p, q, a))
        while i + 1 < len(a) or j + 1 < len(b):
            ways = []
            if i + 1 < len(a):
                ways.append((bad(a[i + 1], b[j]), round(math.dist(a[i + 1][:3], b[j][:3]), 6), 0))
            if j + 1 < len(b):
                ways.append((bad(a[i], b[j + 1]), round(math.dist(a[i][:3], b[j + 1][:3]), 6), 1))
            assert not min(ways)[0], (name, "no way past the dip", a[i], b[j])
            if min(ways)[2] == 0:
                tri, i = (a[i], a[i + 1], b[j]), i + 1
            else:
                tri, j = (a[i], b[j + 1], b[j]), j + 1
            if slot == _road.KERB and all(abs(p[1] - Y0) < 1e-9 and p[2] > z_verge for p in tri):
                continue  # that line is the kerb's back but for the floors
            floors = [p[3] for p in tri if p[3]]
            s = _road.ASPHALT if any((j0, -1) in floors and (j0, 1) in floors for j0 in joints) else slot
            for turned in (False, True):
                faces.append([vert(p, turned) for p in tri])
                mats.append(index[s])
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.polygons.foreach_set("material_index", mats)
    me.update()
    return scene.link(bpy.data.objects.new(name, me))


def paint(name):
    """The dashes but the one at x = 0, and the bars, each cut where the crown's slope changes."""
    quads = []
    for a, b in _road.dash_spans(-_road.CENTER_HALF, _road.CENTER_HALF):
        if a > 0:
            w = _road.PAINT_W / 2
            px = BAR_PX / ATLAS
            quads.append([((x, y, _road.PAINT_Z), (0.1 + (x - a) * px, DASH_V + y * px / 16))
                          for x, y in ((a, -w), (b, -w), (b, w), (a, w))])
    for yc, row in zip(BARS, BAR_ROWS):
        lo, hi = yc - BAR_W / 2, yc + BAR_W / 2
        cuts = [lo, *([FACE / 2] if lo < FACE / 2 < hi else []), hi]
        for p, q in zip(cuts, cuts[1:]):
            quads.append([((x, y, road_top(y) + LIFT),
                           ((BAR_U + (x + BAR_X) * BAR_PX) / ATLAS, (row + (y - lo) * BAR_PX) / ATLAS))
                          for x, y in ((-BAR_X, p), (BAR_X, p), (BAR_X, q), (-BAR_X, q))])
    quads += [[((-x, -y, z), t) for (x, y, z), t in q] for q in quads]
    me = bpy.data.meshes.new(name)
    me.from_pydata([p for q in quads for p, _ in q], [],
                   [f for i in range(len(quads)) for f in ((4 * i, 4 * i + 1, 4 * i + 2), (4 * i, 4 * i + 2, 4 * i + 3))])
    layer = me.uv_layers.new(name="UVMap")
    flat = [t for q in quads for _, t in q]
    for loop, d in zip(me.loops, layer.data):
        d.uv = flat[loop.vertex_index]
    me.update()
    assert all(p.normal.z > 0.99 for p in me.polygons)
    return scene.link(bpy.data.objects.new(name, me))


# --- the paving --------------------------------------------------------------------------------------
class Tris(ts.Tris):
    def refine(self, count):
        """Splits the longest edge, in every triangle on it, until there are `count` triangles. The rounded ends stay
        whole, a split that would leave a sliver is passed over, and none lands on the road's joints at |x| = 6."""
        seam = {tuple(round(c, 4) for c in p) for p in ((ts.END_X, Y0), *ts.ARC)}

        def height(c):
            return 2 * abs(self.area(c)) / max(math.dist(c[i][0], c[i - 1][0]) for i in range(3))
        while len(self.tris) < count:
            edges = {}
            for i, (c, _) in enumerate(self.tris):
                for e in range(3):
                    k = tuple(sorted(tuple(round(v, 6) for v in c[j][0]) for j in (e, (e + 1) % 3)))
                    edges.setdefault(k, []).append((i, e))
            for k in sorted(edges, key=lambda k: (-round(math.dist(*k), 4), k)):
                if all((round(abs(p[0]), 4), round(p[1], 4)) in seam for p in k):
                    continue
                if abs(abs(k[0][0] + k[1][0]) / 2 - _road.CENTER_HALF) < 0.003:
                    continue
                new = []
                for i, e in edges[k]:
                    c, isl = self.tris[i]
                    p, q, o = c[e], c[(e + 1) % 3], c[(e + 2) % 3]
                    m = tuple(tuple((x + y) / 2 for x, y in zip(p[j], q[j])) for j in (0, 1))
                    new += [((p, m, o), isl), ((m, q, o), isl)]
                if min(height(c) for c, _ in new) > 0.03:
                    break
            else:
                raise AssertionError(("no edge left to split", len(self.tris), count))
            gone = {i for i, _ in edges[k]}
            self.tris = [t for i, t in enumerate(self.tris) if i not in gone] + new

    def tops(self, pts, uv_of):
        """A polygon of the paving's top, in either order seen from above."""
        turn = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))
        self.island()
        self.poly([((x, y, pave_top(x, y)), uv_of(x, y)) for x, y in (pts if turn > 0 else pts[::-1])])


def first_flag(rank):
    strip, u, _, back = rank
    lengths = next(f for v, _, f in ranks(strip) if v == u)
    return lengths[-1 if back else 0]


def order_ranks():
    """[(rank, x0, x1)] from -RUN to RUN. The street's ranks run in to X0 = -4.659 and X1 = 4.759; between, other
    ranks are fitted (under 3 %, a flare's under 14 %) so that joints fall on +-DIP0 and +-DIP1. The six ranks whose
    first flag can end on the fold lie once each between the ramps."""
    street, x = [], -RUN
    for r in ts.shuffled():
        street.append((r, x, x + r[2]))
        x += r[2]
    left, right = street[:8], street[22:]
    x0, x1 = left[-1][2], right[0][1]
    every = [(s, u, w) for s in (0, 1) for u, w, _ in ranks(s)]
    dipped = [(*r, b) for r in every for b in (False, True) if 0.55 < first_flag((*r, b)) < 0.71]
    narrow = [r for r in dipped if r[2] < 0.60]
    assert len({r[:2] for r in dipped}) == 6 and len(narrow) == 2, dipped

    def fitting(length):
        return [c for n in (3, 4) for c in itertools.permutations(every, n) if abs(length / sum(r[2] for r in c) - 1) < 0.03]
    rng = random.Random(20261228)
    outside = fitting(-DIP1 - x0), fitting(x1 - DIP1)
    best = None
    for _ in range(60000):
        a, b = rng.sample(narrow, 2)
        mid = rng.sample(dipped, 6)
        before, after = (rng.choice(c) for c in outside)
        last, gap = {}, 99
        for i, r in enumerate([*(r[0] for r in left), *before, a, *mid, b, *after, *(r[0] for r in right)]):
            gap = min(gap, i - last.get(r[:2], -99))
            last[r[:2]] = i
        if best is None or gap > best[0]:
            best = (gap, (before, -DIP1), ((a,), -DIP0), (mid, DIP0), ((b,), DIP1), (after, x1))
    row, x = [], x0
    for part, until in best[1:]:
        k = (until - x) / sum(r[2] for r in part)
        assert abs(k - 1) < 0.14, k
        for r in part:
            row.append((r if len(r) == 4 else (*r, rng.random() < 0.5), x, x + r[2] * k))
            x += r[2] * k
        x = until
        row[-1] = (*row[-1][:2], until)
    print(f"town crossing: a rank meets its repeat no nearer than {best[0]} ranks; middle", [round(a, 3) for _, a, _ in row])
    return left + row + right


def laid(rank, x0, x1, dipped):
    """The set's (u, v) over a rank laid from x0 to x1."""
    strip, u, w, back = rank
    first = first_flag(rank)

    def f(x, y):
        d = y - Y0
        if dipped:
            deep = BACK - Y0
            d = d * first / deep if d <= deep else first + (d - deep) * (FLAG_W - first) / (FLAG_W - deep)
        a = (x - x0) * w / (x1 - x0)
        return (u + w - a, (strip + 1) * FLAG_W - d) if back else (u + a, strip * FLAG_W + d)
    return f


CUT = math.hypot(DIP1 - DIP0, BACK - Y0) * STRIP
CUT_X, CUT_Y = CUT / (BACK - Y0), CUT / (DIP1 - DIP0)  # the fold's joint along the flag's two sides


def clear_joint():
    """(start, length) of the longest stretch of the joint between the set's two strips that no rank's joint meets."""
    at = sorted(u + n * TILE_M for s in (0, 1) for u, _, _ in ranks(s) for n in (0, 1, 2))
    a, b = max(((p, q) for p, q in zip(at, at[1:]) if p >= TILE_M - 0.01), key=lambda k: round(k[1] - k[0], 6))
    return a + 0.04, b - a - 0.08


JOINT_U, JOINT_L = clear_joint()


def flare(tm, s, uv_of):
    """The rank between DIP0 and DIP1 toward s: a slope from the kerb's ramp and a flat corner, with the set's own
    joint cut along the fold, and the flags behind."""
    p, q = (s * DIP1, Y0), (s * DIP0, BACK)
    p1, q1, corner = (p[0], Y0 + CUT_Y), (s * (DIP0 + CUT_X), BACK), (p[0], BACK)
    tm.tops([(s * DIP0, Y0), p, q], uv_of)
    tm.tops([p1, corner, q1], uv_of)
    d = math.dist(p, q)
    ux, uy = (q[0] - p[0]) / d, (q[1] - p[1]) / d
    if s > 0:
        ux, uy = -ux, -uy
    o = q if s > 0 else p
    tm.tops([p, p1, q1, q], lambda x, y: (JOINT_U + ((x - o[0]) * ux + (y - o[1]) * uy) * JOINT_L / d,
                                          FLAG_W - STRIP / 2 + (y - o[1]) * ux - (x - o[0]) * uy))
    tm.tops([q, q1, corner, (p[0], Y1), (q[0], Y1)], uv_of)


def pavement(lod, row):
    """The pavement at y > 0."""
    tm = Tris()
    if lod == 2:
        for s in (1, -1):
            ts.end(tm, s, DIP1)

        def f(x, y):
            return ts.top(x, y, -1, "flags")[1]
        tm.tops([(-DIP1, Y0), (-DIP0, BACK), (DIP0, BACK), (DIP1, Y0), (DIP1, Y1), (-DIP1, Y1)], f)
        tm.tops([(-DIP0, Y0), (DIP0, Y0), (DIP0, BACK), (-DIP0, BACK)], f)
        for s in (1, -1):
            tm.tops([(s * DIP0, Y0), (s * DIP1, Y0), (s * DIP0, BACK)], f)
        xs = outer = [-DIP1, DIP1]
    else:
        for s in (1, -1):
            ts.end(tm, s, RUN, (10.55, 11.2, ts.CX))
        for rank, a, b in row:
            dipped = max(abs(a), abs(b)) < DIP1 + 1e-6
            f = laid(rank, a, b, dipped)
            if dipped and min(abs(a), abs(b)) > DIP0 - 1e-6:
                flare(tm, 1 if a > 0 else -1, f)
            elif dipped:
                tm.tops([(a, Y0), (b, Y0), (b, BACK), (a, BACK)], f)
                tm.tops([(a, BACK), (b, BACK), (b, Y1), (a, Y1)], f)
            else:
                extra = [(x, y) for x in (a, b) if abs(abs(x) - DIP1) < 1e-6 for y in (Y0 + CUT_Y, BACK)]
                right = [p for p in extra if p[0] == b]
                left = [p for p in extra if p[0] == a]
                tm.tops([(a, Y0), (b, Y0), *right, (b, Y1), (a, Y1), *left[::-1]], f)
        xs = [row[0][1], *(b for _, _, b in row)]
        xs[0], xs[-1] = -RUN, RUN
        n = len(xs) - 1
        outer = xs if lod == 0 else [xs[round(n * i / 5)] for i in range(6)]

    def e(x, y):
        return (x, y, TOP), (x + 4 * TILE_M, y - Y1 + 2 * FLAG_W)
    tm.island()
    if lod == 0:
        for p, q in zip(xs, xs[1:]):
            tm.poly([e(p, Y1), e(q, Y1), e(q, Y2), e(p, Y2)])
    else:
        tm.poly([*(e(x, Y1) for x in xs), *(e(x, Y2) for x in outer[::-1])])
    tm.island()
    ts.wall(tm, [(x, Y2) for x in outer[::-1]], [4 * TILE_M - x for x in outer[::-1]])
    return tm


# --- the paint's wear --------------------------------------------------------------------------------
def noise(rng, h, w, cell):
    """Value noise in 0..1 with `cell` px between its values, smooth between them."""
    ny, nx = int(h / cell) + 3, int(w / cell) + 3
    g = rng.random((ny, nx))
    y, x = np.arange(h) / cell, np.arange(w) / cell
    j, i = y.astype(int), x.astype(int)
    fy, fx = y - j, x - i
    fy, fx = (fy * fy * (3 - 2 * fy))[:, None], (fx * fx * (3 - 2 * fx))[None, :]
    a = g[np.ix_(j, i)] * (1 - fx) + g[np.ix_(j, i + 1)] * fx
    b = g[np.ix_(j + 1, i)] * (1 - fx) + g[np.ix_(j + 1, i + 1)] * fx
    return a * (1 - fy) + b * fy


def fractal(rng, h, w, cell, octaves):
    out, total = np.zeros((h, w)), 0.0
    for o in range(octaves):
        k = 0.6 ** o
        out += k * noise(rng, h, w, max(cell / 2 ** o, 1.0))
        total += k
    return out / total


def blur(a):
    p = np.pad(a, 1, mode="edge")
    p = (p[:-2] + 2 * p[1:-1] + p[2:]) / 4
    return (p[:, :-2] + 2 * p[:, 1:-1] + p[:, 2:]) / 4


def cracks(rng, h, w, count):
    """Fine cracks, 0..1: walks along the bar in short straight runs with sharp turns, wide in places and hair-thin
    in others, now and then forked."""
    out = np.zeros((h, w))
    starts = (np.arange(count) + rng.uniform(0.15, 0.85, count)) / count
    walks = [(x * w, rng.uniform(0.2, 0.8) * h, rng.choice((-1, 1)) * rng.uniform(0.05, 0.45), rng.uniform(0.16, 0.42) * w, 1.0)
             for x in starts]
    ys, xs = np.mgrid[-3:4, -3:4]
    while walks:
        x, y, home, length, width = walks.pop()
        s, a, run, r = 0.0, home, 0.0, width
        while s < length and 5 <= x < w - 5 and 5 <= y < h - 5:
            if run <= 0:
                run = rng.uniform(5, 20)
                a = home + rng.choice((-1, 1)) * rng.uniform(0.1, 0.75)
                r = width * rng.choice((0.6, 0.9, 1.3, 2.0))
                if width == 1.0 and rng.random() < 0.09:
                    walks.append((x, y, a + rng.choice((-1, 1)) * rng.uniform(0.7, 1.4), rng.uniform(0.03, 0.08) * w, 0.6))
            a += rng.normal(0, 0.10)
            x, y, s, run = x + 0.7 * math.cos(a), y + 0.7 * math.sin(a), s + 0.7, run - 0.7
            iy, ix = int(y), int(x)
            d = np.hypot(ys + iy - y, xs + ix - x)
            at = (slice(iy - 3, iy + 4), slice(ix - 3, ix + 4))
            out[at] = np.maximum(out[at], np.clip(r * min(1.0, 4 * (1 - s / length), 0.2 + 5 * s / length) + 0.4 - d, 0, 1))
    return out


def linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def write_albedo(path):
    """The paint's albedo and the share of each bar still painted. Texel rows from V = 0 up, as Blender stores them."""
    kit = pathlib.Path(__file__).resolve().parents[3] / "assets/kit"
    stem = json.loads((kit / "manifest.json").read_text())["materials"]["asphalt"]
    n, px = bake.load_png(str(kit / f"{stem['maps']['albedo']}.png"))
    stone = linear(px[:, :3].reshape(n, n, 3).astype(np.float64))
    grey = stone.mean(axis=2)
    # The set's broad pale patches never match the road's round a bar: level them, keep the grain.
    f = np.fft.rfft2(grey)
    k = np.hypot(np.fft.fftfreq(n)[:, None], np.fft.rfftfreq(n)[None, :]) * n
    stone *= (grey.mean() / np.fft.irfft2(f * np.exp(-(k / 12) ** 2), s=(n, n)))[..., None]
    order = np.empty(n * n)
    order[np.argsort(grey.ravel(), kind="stable")] = np.linspace(0, 1, n * n)
    grain = order.reshape(n, n)  # the asphalt's pale chippings stand proud and lose their paint first
    step = n / stem["tileM"] / BAR_PX
    h, w, pad = round(BAR_W * BAR_PX), round(2 * BAR_X * BAR_PX), 8
    out = np.ones((ATLAS, ATLAS, 3))
    left = []
    for k, row in enumerate(BAR_ROWS):
        rng = np.random.default_rng(20261228 + k)
        yy, xx = np.mgrid[0:h, 0:w]
        jy, jx = ((yy * step + 311 * k).astype(int) % n), ((xx * step + 97 * k).astype(int) % n)
        g = 0.55 * grain[jy, jx] + 0.45 * noise(rng, h, w, 2.2)
        # Metres in from the bar's edge, which wanders.
        edge = np.minimum(np.minimum(yy + 0.5, h - yy - 0.5), np.minimum(xx + 0.5, w - xx - 0.5) * 0.8) / BAR_PX
        edge -= 0.015 * np.clip(fractal(rng, h, w, 22, 4) - 0.36, 0, 1) / 0.4
        # Wheels run 0.75 and 2.25 from the axis.
        y = BARS[k] - BAR_W / 2 + (yy + 0.5) / BAR_PX
        wheel = np.maximum(np.exp(-((y - 0.75) / 0.18) ** 2), np.exp(-((y - 2.25) / 0.18) ** 2))
        patches = np.clip((fractal(rng, h, w, 100, 4) - 0.46) / 0.24, 0, 1)
        ends = np.exp(-np.minimum(xx, w - xx) / BAR_PX / 0.25)
        thick = 1.04 - 0.80 * np.exp(-np.maximum(edge, 0) / 0.007) - 0.26 * wheel * (0.25 + patches) \
            - 0.34 * patches * (0.45 + ends) - 0.16 * ends
        thick[edge <= 0] = -0.2
        cover = np.clip((thick - g) / 0.10 + 0.5, 0, 1)
        crack = cracks(rng, h, w, 5)
        cover *= 1 - 0.94 * crack
        cover = 0.75 * cover + 0.25 * blur(cover)
        # Thin paint is greyer, dirt lies in broad soft patches, and the grain dents it.
        tone = 1.0 - 0.16 * fractal(rng, h, w, 70, 5) - 0.16 * np.clip(g - 0.40, 0, 1) - 0.22 * np.clip(0.95 - thick, 0, 0.6)
        paint_c = tone[..., None] * np.array([1.0, 0.99, 0.97])
        under = stone[jy, jx] / np.array(PAINT_COLOR)
        c = under * (1 - cover[..., None]) + paint_c * cover[..., None]
        left.append(float(cover.mean()))
        block = np.pad(c, ((pad, pad), (pad, pad), (0, 0)), mode="edge")
        out[row - pad:row + h + pad, BAR_U - pad:BAR_U + w + pad] = block
    rgba = np.ones((ATLAS * ATLAS, 4), np.float32)
    rgba[:, :3] = srgb(out).reshape(-1, 3)
    bake.write_png(ATLAS, rgba, str(path), non_color=False)
    print("town crossing: share of each bar painted", [round(x, 3) for x in left])
    return left


def write_masks(path, size, ao):
    """The street's masks, with the paint's own rows below the paving walls' and above the road's."""
    ts.write_masks(path, size, ao)
    _, px = bake.load_png(str(path))
    px = px.reshape(size, size, 4)
    v = (np.arange(size) + 0.5) / size
    px[(v > PAINT_ROWS) | (v < WALL_ROWS)] = (ts.SNOW, ts.WET, 0.0, 1.0)
    bake.write_png(size, px.reshape(-1, 4), str(path))


# --- checks ------------------------------------------------------------------------------------------
def check_symmetry(o):
    pts = {tuple(round(c, 4) + 0.0 for c in v.co) for v in o.data.vertices}
    lost = [p for p in pts if (-p[0] + 0.0, -p[1] + 0.0, p[2]) not in pts]
    assert not lost, (o.name, "not itself turned half round", lost[:4])


def check_closed(o):
    """Every edge of the paving has two faces, but along the kerb and the walls' foot."""
    me = o.data
    seen = {}
    for p in me.polygons:
        for a, b in p.edge_keys:
            seen[a, b] = seen.get((a, b), 0) + 1
    for (a, b), n in seen.items():
        p, q = me.vertices[a].co, me.vertices[b].co
        rim = all(abs(abs(v.y) - Y0) < 1e-5 for v in (p, q)) or all(abs(v.z - ts.FOOT) < 1e-5 for v in (p, q))
        assert n == (1 if rim else 2), (o.name, "open edge", n, tuple(p), tuple(q))


def check_tops(pave, bed_):
    """The paving's tops and the kerb follow the contract's dip and meet along the kerb's back, and the road's joints
    at |x| = 6 hold only its own section."""
    ups = 0
    for p in pave.data.polygons:
        if p.normal.z > 0.5:
            ups += 1
            for i in p.vertices:
                x, y, z = pave.data.vertices[i].co
                assert abs(z - pave_top(x, abs(y))) < 1e-5, (pave.name, (x, y, z))
            c = p.center
            assert abs(c.z - pave_top(c.x, abs(c.y))) < 1e-5, (pave.name, "a face across a fold", tuple(c))
    assert ups
    back = {round(v.co.x, 4) for v in pave.data.vertices if abs(v.co.y - Y0) < 1e-5}
    assert {-DIP1, -DIP0, DIP0, DIP1} <= back
    for v in bed_.data.vertices:
        x, y, z = v.co
        if abs(abs(y) - Y0) < 1e-5 and z > _road.VERGE_TOP + 1e-5:
            assert abs(z - kerb_top(x)) < 1e-5, (bed_.name, (x, y, z))
    for p in bed_.data.polygons:
        c = [bed_.data.vertices[i].co for i in p.vertices]
        for a, b in zip(c, c[1:] + c[:1]):
            for k in range(1, 20):
                q = a.lerp(b, k / 20)
                if FACE - 1e-5 < abs(q.y) < Y0 + 1e-5:
                    assert q.z < kerb_top(q.x) + 1e-5, (bed_.name, "a face of the kerb over its top", tuple(q))
    for p in bed_.data.polygons:
        if p.material_index == 0 and p.normal.z > 0.99:
            assert abs(p.center.z - road_top(p.center.y)) < 1e-5 or abs(p.center.y) > FACE, (bed_.name, tuple(p.center))
    for v in pave.data.vertices:
        assert abs(abs(v.co.x) - _road.CENTER_HALF) > 0.002, (pave.name, "on the road's joint", tuple(v.co))
    section = {(round(v.co.y, 4) + 0.0, round(v.co.z, 4)) for v in bed_.data.vertices if abs(v.co.x - _road.CENTER_HALF) < 0.001}
    assert section == {(round(t, 4), round(z, 4)) for t, z in _road.PROFILE}, sorted(section)


def fold_sharp(o):
    """The dip's folds are 9 to 12 degrees, under the angle `finish` keeps sharp; smoothed they would shade across the
    flat flags. After `finish`, before the verge's normals."""
    me = o.data
    faces = {}
    for p in me.polygons:
        for k in p.edge_keys:
            faces.setdefault(k, []).append(p.normal)
    n = 0
    for e in me.edges:
        f = faces.get(e.key, [])
        mid = (me.vertices[e.vertices[0]].co + me.vertices[e.vertices[1]].co) / 2
        if len(f) == 2 and f[0].angle(f[1]) > math.radians(3) and abs(mid.x) < DIP1 + 0.02 and FACE - 0.01 < abs(mid.y) < BACK + 0.01:
            e.use_edge_sharp = True
            n += 1
    assert n >= 8, (o.name, n)


def check_masks(path, paint_, pave):
    """Under the paint the masks hold the street's snow and wetness and no shade, and the paving's walls keep theirs."""
    size, px = bake.load_png(str(path))
    px = px.reshape(size, size, 4)
    want = np.array([ts.SNOW, ts.WET, 0.0, 1.0])
    for p in paint_.data.polygons:
        uvs = np.array([paint_.data.uv_layers["UVMap"].data[li].uv for li in p.loop_indices])
        (u0, v0), (u1, v1) = uvs.min(axis=0) * size, uvs.max(axis=0) * size
        under = px[int(v0) - 1:int(v1) + 2, int(u0):int(u1) + 1]
        assert np.abs(under - want).max() < 0.01, (str(path), "the paint reads the masks at", uvs.tolist())
    low = min(pave.data.uv_layers["UVMap"].data[li].uv[1] for p in pave.data.polygons if abs(p.normal.z) < 0.5 for li in p.loop_indices)
    assert low > WALL_ROWS + 2 / size, low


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

    def road(name, n, joints):
        o = bed(name, n, joints)
        for s in _road.SLOTS:
            o.data.materials.append(mats[s])
        uv.planar_cap_uv(o)
        layer = o.data.uv_layers["UVMap"].data
        for p in o.data.polygons:  # a groove's floor on the kerb's face: with no area on the map it gets no tangent
            if p.material_index == 0 and p.normal.z < 0.95:
                for li in p.loop_indices:
                    z = o.data.vertices[o.data.loops[li].vertex_index].co.z
                    layer[li].uv[1] += math.copysign(z, p.center.y) / (2 * hexgeo.HEX_R)
        return o
    row = order_ranks()
    parts = []
    for i, n in enumerate(segments):
        name = f"{piece}_lod{i}"
        b, pt = road(f"{name}_bed", n, JOINTS if i == 0 else ()), paint(f"{name}_paint")
        pt.data.materials.append(mats[_road.PAINT])
        half = pavement(i, row)
        print(f"{piece}: LOD{i} bed {geom.tri_count(b)}, paint {geom.tri_count(pt)}, paving {2 * len(half.tris)}")
        if i == 0:
            half.refine((tris0 - geom.tri_count(b) - geom.tri_count(pt)) // 2)
        pave = half.turned().obj(f"{name}_pave", mats[ts.PAVING])
        parts.append((b, pt, pave))
        ts.check_mesh(pave)
        check_closed(pave)
        check_tops(pave, b)
        for o in parts[-1]:
            check_symmetry(o)
        over = ts.overlay(i).obj("check_overlay", mats[ts.PAVING])
        ts.check_join(pave, over)
        bpy.data.objects.remove(over, do_unlink=True)
    bpy.context.view_layer.update()
    density = uv.measure_texel_density(parts[0][2], 1024 * ts.UV_TILES)
    paint_density = uv.measure_texel_density(parts[0][1], ATLAS)
    print(f"{piece}: texel density paving {density}, paint {paint_density}")
    # The kerb's grooves are far below the masks' texels.
    plain = road(f"{piece}_bake", segments[0], ())
    signature = bake.receiver_signature([plain])
    size, ao = _road.MASK_SIZE, None
    if not skip:
        bake.setup_cycles(samples=64)
        img = bake.new_image(f"{piece}.ao", size, non_color=True)
        bake.bake_to(plain, "AO", img, margin=12)
        tmp = bake.save_png(img, str(out / f"{piece}.ao.tmp.png"))
        ao = bake.load_png(tmp)[1][:, 0]
        os.remove(tmp)
    bpy.data.objects.remove(plain, do_unlink=True)
    write_masks(out / f"{piece}.masks.png", size, ao)
    check_masks(out / f"{piece}.masks.png", parts[0][1], parts[0][2])
    painted = write_albedo(out / f"{piece}.albedo.png")
    lods = [geom.join(list(p), f"{piece}_lod{i}") for i, p in enumerate(parts)]
    tris = ts.finish(piece, root, lods)
    for o in lods:
        fold_sharp(o)
        _road.verge_normals_up(o)
    budgets.check(tris, "center", piece)
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    for n, (sx, sy) in enumerate(((1, 1), (1, -1), (-1, 1), (-1, -1))):
        export.add_socket(f"anchor-prop-{n}", (sx * 6.4, sy * 3.62, TOP), root, kind="lamp", radius=0.18)
    for n, s in ((4, 1), (5, -1)):
        export.add_socket(f"anchor-prop-{n}", (s * BEACON[0], s * BEACON[1], TOP), root, kind="beacon", radius=0.15)
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                           channels={"masks": {"size": size, "colorspace": "linear"},
                                     "albedo": {"size": ATLAS, "colorspace": "srgb"}},
                           texelDensityPxPerM=density, paintTexelDensityPxPerM=paint_density,
                           paintedShare=[round(x, 4) for x in painted],
                           profile=[list(p) for p in _road.PROFILE], dashPeriodM=_road.DASH_PERIOD,
                           pavement=ts.measures(), crossing=measures(), skipped=skip)


def measures():
    return {"bars": list(BARS), "barWidth": BAR_W, "barHalfLength": BAR_X, "paintLift": LIFT,
            "dip": {"low": LOW, "from": DIP0, "to": DIP1, "back": BACK}, "kerbJoints": list(JOINTS),
            "beacon": [-BEACON[0], BEACON[1]]}
