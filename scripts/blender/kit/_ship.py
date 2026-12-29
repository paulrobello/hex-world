"""Ship helpers for `ship_drifter`: a closed-deck hull loft with a round counter stern, trim-mapped
primitives, the numpy-painted trim atlas and the island packer for the painted parts. The mesh
accumulator, the node math and the material setup are `_boat.py`'s.

Atlas (2048 px, PPM px/m): rows of timber that many faces share, each at true scale (`uvr`), and a band
over them (`RESERVED`) where every face of a colour slot has its own island for the baked AO. A
world-space tileable set cannot be used: it would slide over the planks as the ship moves."""
import math

import bmesh
import bpy
import numpy as np
from mathutils import Vector

import _boat as B
from lib import scene

ATLAS = 2048
PPM = 270.0
GUT = 10  # px between rows; the painter runs each row's edge into its half
PANEL = 7.5  # usable length of a row (m)
UNIQUE = "planks"

# name: (first px row, height m). Rows span the atlas width.
_rows = [("deck", 2.02), ("cover", 0.25), ("timber", 0.62), ("bulwark", 0.62), ("varnish", 0.35), ("ivar", 0.36),
         ("house", 1.02), ("misc", 1.02)]
ROWS = {}
_y = GUT // 2
for _n, _h in _rows:
    ROWS[_n] = (_y, _h)
    _y += math.ceil(_h * PPM) + GUT
RESERVED = (_y + 2, ATLAS - 3)  # px rows of the colour slots' islands
# Patches inside rows: (row, s0, t0, length, height) in m.
PATCH = {"ext": ("house", 0.0, 0.0, 3.7, 1.02), "int": ("house", 3.78, 0.0, 3.72, 1.02),
         "hatch": ("misc", 0.0, 0.0, 2.0, 1.02), "floor": ("misc", 2.05, 0.0, 1.95, 1.02),
         "ceil": ("misc", 4.05, 0.0, 1.95, 1.02), "dark": ("misc", 6.05, 0.5, 1.45, 0.52)}
for _n, (_, _h) in ROWS.items():
    PATCH.setdefault(_n, (_n, 0.0, 0.0, PANEL, _h))


def uvr(name, s, t):
    """UV of the point (s along, t up; m) of a row or patch, clamped to it."""
    row, s0, t0, ls, ht = PATCH[name]
    s, t = min(max(s, 0.0), ls), min(max(t, 0.0), ht)
    return ((4 + (s0 + s) * PPM) / ATLAS, (ROWS[row][0] + (t0 + t) * PPM) / ATLAS)


def girth(k, chord, name):
    """t of the k-th edge round a bar: out and back over the row as often as its height needs."""
    m = max(int(PATCH[name][4] / max(chord, 1e-6)), 1)
    k = k % (2 * m)
    return chord * min(k, 2 * m - k)


class Mesh(B.Mesh):
    def __init__(self, prefix, slots):
        super().__init__(prefix, slots)
        self.uvl = self.bm.loops.layers.uv.new("UVMap")

    def tface(self, pts, uvs, expect=None, slot=UNIQUE):
        """A face with given UVs; skipped when it has no area (rows that close on the centreline)."""
        cos = [v.co if isinstance(v, bmesh.types.BMVert) else Vector(v) for v in pts]
        area = sum(((cos[i] - cos[0]).cross(cos[i + 1] - cos[0]) for i in range(1, len(cos) - 1)), Vector())
        if area.length < 2e-6:
            return None
        vs = [v if isinstance(v, bmesh.types.BMVert) else self.bm.verts.new(Vector(v)) for v in pts]
        f = self.bm.faces.new(vs)
        f.material_index = self.idx[slot]
        for lo, uv in zip(f.loops, uvs):
            lo[self.uvl].uv = uv
        if expect is not None:
            f.normal_update()
            if f.normal.dot(Vector(expect)) < 0:
                f.normal_flip()
        return f

    def quad(self, o, a, b, name, n, s0=0.0, t0=0.0, swap=False):
        """The rectangle o, o + a, o + a + b, o + b, mapped at true scale on patch `name` (s along a,
        t along b; `swap` turns the grain along b)."""
        o, a, b = Vector(o), Vector(a), Vector(b)
        la, lb = a.length, b.length
        st = [(0, 0), (la, 0), (la, lb), (0, lb)]
        uvs = [uvr(name, s0 + (t if swap else s), t0 + (s if swap else t)) for s, t in st]
        return self.tface([o, o + a, o + a + b, o + b], uvs, n)

    def tbox(self, lo, hi, name, skip=(), s0=0.0):
        """Axis box in trim timber, the grain along each face's longer side."""
        lo, hi = Vector(lo), Vector(hi)
        for ax in range(3):
            o = [k for k in range(3) if k != ax]
            for sg in (1, -1):
                if f"{'+' if sg > 0 else '-'}{'xyz'[ax]}" in skip:
                    continue
                p = lo.copy()
                p[ax] = hi[ax] if sg > 0 else lo[ax]
                a, b = Vector(), Vector()
                a[o[0]], b[o[1]] = hi[o[0]] - lo[o[0]], hi[o[1]] - lo[o[1]]
                if a.length < b.length:
                    a, b = b, a
                n = Vector()
                n[ax] = sg
                self.quad(p, a, b, name, n, s0)

    def rings(self, rings, slot, trim=None, caps=(False, False), inside=False, s0=0.0):
        """Skin over rings of equal point counts [(centre, points)]. With `trim` the length runs along s
        and the girth goes out and back over t."""
        vs = [[self.v(p) for p in pts] for _, pts in rings]
        cs = [Vector(c) for c, _ in rings]
        n = len(vs[0])
        run = s0
        for i in range(len(vs) - 1):
            step = max((vs[i + 1][0].co - vs[i][0].co).length, 1e-4)
            chord = max((vs[i][1].co - vs[i][0].co).length, (vs[i + 1][1].co - vs[i + 1][0].co).length)
            for k in range(n):
                j = (k + 1) % n
                q = [vs[i][k], vs[i][j], vs[i + 1][j], vs[i + 1][k]]
                cq = sum((v.co for v in q), Vector()) / 4
                axis = cs[i + 1] - cs[i]
                if axis.length > 1e-5:
                    ca = cs[i] + axis * max(0.0, min(1.0, (cq - cs[i]).dot(axis) / axis.length_squared))
                else:
                    ca = cs[i]
                ex = cq - ca
                if axis.length > 1e-5 and trim is None and ex.length < 1e-6:
                    ex = axis
                if inside:
                    ex = -ex
                if trim:
                    t0, t1 = girth(k, chord, trim), girth(k + 1, chord, trim)
                    uvs = [uvr(trim, run, t0), uvr(trim, run, t1), uvr(trim, run + step, t1), uvr(trim, run + step, t0)]
                else:
                    uvs = [(0, 0)] * 4
                self.tface(q, uvs, ex, slot)
            run += step
        for end, on in ((0, caps[0]), (-1, caps[1])):
            if on:
                nx = (cs[0] - cs[1]) if end == 0 else (cs[-1] - cs[-2])
                r = (vs[end][0].co - cs[end]).length
                uvs = [uvr(trim, 0.1 + (v.co - cs[end]).dot(_u(nx)), r + (v.co - cs[end]).dot(nx.normalized().cross(_u(nx))))
                       for v in vs[end]] if trim else [(0, 0)] * n
                self.tface(vs[end], uvs, nx, slot)

    def tube2(self, pts, radii, n, slot, trim=None, caps=(False, False), phase=0.5, s0=0.0):
        """A round bar through `pts` with a radius at each."""
        pts = [Vector(p) for p in pts]
        out = []
        for i, p in enumerate(pts):
            d = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
            out.append((p, ring_pts(p, d, radii[i], n, phase)))
        self.rings(out, slot, trim, caps, s0=s0)

    def lathe(self, base, profile, n, slot, trim=None, caps=(False, False), axis=(0, 0, 1), inside=False, phase=0.5):
        """Turned part: profile [(r, h)] along `axis` from `base`. A step of equal h is a flat ledge."""
        ax = Vector(axis).normalized()
        base = Vector(base)
        vs, u = [], _u(ax)
        w = ax.cross(u)
        for r, h in profile:
            c = base + ax * h
            vs.append([self.v(c + (u * math.cos(2 * math.pi * (k + phase) / n) + w * math.sin(2 * math.pi * (k + phase) / n)) * r)
                       for k in range(n)])
        run = 0.0
        for i in range(len(profile) - 1):
            (r0, h0), (r1, h1) = profile[i], profile[i + 1]
            step = math.hypot(r1 - r0, h1 - h0)
            chord = 2 * max(r0, r1) * math.sin(math.pi / n)
            for k in range(n):
                j = (k + 1) % n
                a = 2 * math.pi * (k + 0.5 + phase) / n
                rad = u * math.cos(a) + w * math.sin(a)
                ex = rad * (h1 - h0) - ax * (r1 - r0)
                if inside:
                    ex = -ex
                uvs = [(0, 0)] * 4
                if trim:
                    t0, t1 = girth(k, chord, trim), girth(k + 1, chord, trim)
                    uvs = [uvr(trim, run, t0), uvr(trim, run, t1), uvr(trim, run + step, t1), uvr(trim, run + step, t0)]
                self.tface([vs[i][k], vs[i][j], vs[i + 1][j], vs[i + 1][k]], uvs, ex, slot)
            run += step
        for end, on in ((0, caps[0]), (-1, caps[1])):
            if on:
                nx = -ax if end == 0 else ax
                c = base + ax * profile[end][1]
                r = profile[end][0]
                uvs = [uvr("timber" if r > 0.17 else trim, r + (v.co - c).dot(u), r + (v.co - c).dot(w)) for v in vs[end]] if trim else [(0, 0)] * n
                self.tface(vs[end], uvs, nx, slot)


def _u(ax):
    ax = Vector(ax).normalized()
    up = Vector((0, 0, 1)) if abs(ax.z) < 0.9 else Vector((1, 0, 0))
    return (up - ax * up.dot(ax)).normalized()


def ring_pts(c, d, r, n, phase=0.5):
    u = _u(d)
    w = Vector(d).normalized().cross(u)
    return [Vector(c) + (u * math.cos(2 * math.pi * (k + phase) / n) + w * math.sin(2 * math.pi * (k + phase) / n)) * r
            for k in range(n)]


# ---------------------------------------------------------------------------------------------
# Hull form. X is along the ship (bow +), `h` holds the numbers (see ship_drifter.H).

def hb(h, x):
    """Half breadth of the hull at the rail: a full round stern and a finer bow."""
    if x <= h["XM"]:
        t = min((h["XM"] - x) / (h["XM"] + h["L2"]), 1.0)
        return h["HB"] * math.sqrt(max(1 - t ** 4, 0.0)) * (1 - h["TUCK"] * t * t)
    t = min((x - h["XM"]) / (h["L2"] - h["XM"]), 1.0)
    return h["HB"] * max(1 - t ** h["PB"], 0.0)


def zs(h, x):
    """Rail height (the sheer)."""
    if x >= h["XS"]:
        return h["F"] + h["SB"] * ((x - h["XS"]) / (h["L2"] - h["XS"])) ** 2
    return h["F"] + h["SS"] * ((h["XS"] - x) / (h["XS"] + h["L2"])) ** 2


def zd(h, x):
    return zs(h, x) - h["BW"]


def zk(h, x):
    """Lowest point of the hull's body: flat, rising aft into the counter and at the forefoot."""
    if x < h["XC"]:
        t = (h["XC"] - x) / (h["XC"] + h["L2"])
        return -h["T"] + (h["ZC"] + h["T"]) * t ** 1.5
    if x > h["XF"]:
        return -h["T"] + h["KB"] * ((x - h["XF"]) / (h["L2"] - h["XF"])) ** 2.5
    return -h["T"]


def y_at(h, x, z):
    """Half breadth of the hull at height z."""
    top, bot = zs(h, x), zk(h, x)
    s = min(max((top - z) / (top - bot), 0.0), 1.0)
    fl = min(max((x - h["XFL"]) / (h["L2"] - h["XFL"]), 0.0), 1.0)
    ra = min(max((h["XC"] - x) / (h["XC"] + h["L2"]), 0.0), 1.0)
    n = h["N"] - 0.9 * max(fl, ra)
    return hb(h, x) * (1 - s ** n) ** (1 / n) * (1 - h["FLARE"] * fl * fl * (3 - 2 * fl) * s)


def normal(h, x):
    """Outward plan normal (port side) of the rail line."""
    e = 1e-4
    x = min(max(x, -h["L2"] + e), h["L2"] - e)
    d = (hb(h, x + e) - hb(h, x - e)) / (2 * e)
    m = math.hypot(d, 1)
    return -d / m, 1 / m


def offset(h, x, d):
    """The rail line moved d inboard, ended where it meets the centreline at the bow."""
    def at(xx):
        nx, ny = normal(h, xx)
        return xx - nx * d, hb(h, xx) - ny * d
    if d <= 0:
        return at(x) if abs(x) < h["L2"] else (at(x)[0], 0.0)
    if x > 0 and at(x)[1] < 0:
        lo, hi = 0.0, x
        for _ in range(40):
            mid = (lo + hi) / 2
            lo, hi = (mid, hi) if at(mid)[1] > 0 else (lo, mid)
        return at(lo)[0], 0.0
    p = at(x)
    return (p[0], 0.0) if x <= -h["L2"] else p


def fold_stations(h, xs, limit=PANEL - 0.05):
    """`xs` with the stations nearest `limit` of rail length from x = 0, each way, moved onto it: a trim
    row ends there and runs back. Returns (xs, index of the aft fold, of x = 0, of the fore fold)."""
    n = 4000
    out = sorted(xs)
    for sg in (1, -1):
        s, p = 0.0, Vector((0, hb(h, 0)))
        for i in range(1, n + 1):
            x = sg * h["L2"] * i / n
            q = Vector((x, hb(h, x)))
            s += (q - p).length
            p = q
            if s >= limit:
                break
        k = min(range(1, len(out) - 1), key=lambda j: abs(out[j] - x))
        out[k] = x
    zero = min(range(len(out)), key=lambda j: abs(out[j]))
    out[zero] = 0.0
    return out, zero


def runs(pts, zero):
    """Trim s of each station of a line: the length from station `zero`, folded back past PANEL."""
    s = [0.0] * len(pts)
    for i in range(zero + 1, len(pts)):
        s[i] = s[i - 1] + (Vector(pts[i]) - Vector(pts[i - 1])).length
    for i in range(zero - 1, -1, -1):
        s[i] = s[i + 1] + (Vector(pts[i]) - Vector(pts[i + 1])).length
    out = list(s)
    for rng in (range(zero, len(pts)), range(zero, -1, -1)):
        fold, prev = None, rng[0]
        for i in rng:
            if fold is None and s[i] > PANEL + 0.02:
                fold = s[prev]
            if fold is not None:
                out[i] = 2 * fold - s[i]
            prev = i
    return out


# ---------------------------------------------------------------------------------------------
# UV islands of the colour slots.

def face_density(o, p):
    t = [np.array(o.data.uv_layers["UVMap"].data[li].uv) for li in p.loop_indices]
    return math.sqrt(abs(cross2(t[1] - t[0], t[2] - t[0])) / 2 / max(p.area, 1e-12)) * ATLAS


def cross2(a, b):
    return a[0] * b[1] - a[1] * b[0]


def pack_colour_islands(objs, weights):
    """Unwraps every face that is not in the trim slot and shelf-packs the islands, at one scale per
    object weight, into RESERVED. Returns px/m at weight 1 on the 2048 atlas."""
    isl = []
    for o in objs:
        me = o.data
        keep = [i for i, m in enumerate(me.materials) if m.name.split(".")[0].endswith("_" + UNIQUE)]
        trims = {p.index for p in me.polygons if p.material_index in keep}
        saved = {li: tuple(me.uv_layers["UVMap"].data[li].uv) for p in me.polygons if p.index in trims
                 for li in p.loop_indices}
        if len(trims) == len(me.polygons):
            continue
        scene.select_only([o])
        for p in me.polygons:
            p.select = p.index not in trims
        for e in me.edges:
            e.select = False
        for v in me.vertices:
            v.select = False
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_mode(type="FACE")
        bpy.ops.uv.smart_project(angle_limit=1.152, island_margin=0.0, area_weight=0.2)
        bpy.ops.object.mode_set(mode="OBJECT")
        uv = me.uv_layers["UVMap"].data
        for li, c in saved.items():
            uv[li].uv = c
        faces = [p for p in me.polygons if p.index not in trims]
        parent = {p.index: p.index for p in faces}

        def find(a):
            while parent[a] != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a
        seen = {}
        for p in faces:
            lis = list(p.loop_indices)
            for a, b in zip(lis, lis[1:] + lis[:1]):
                key = frozenset((me.loops[k].vertex_index, round(uv[k].uv.x, 5), round(uv[k].uv.y, 5)) for k in (a, b))
                if key in seen:
                    parent[find(p.index)] = find(seen[key])
                seen[key] = p.index
        groups = {}
        for p in faces:
            groups.setdefault(find(p.index), []).append(p)
        for g in groups.values():
            pts, a3, a2 = {}, 0.0, 0.0
            for p in g:
                t = [np.array(uv[li].uv) for li in p.loop_indices]
                a3 += p.area
                a2 += abs(cross2(t[1] - t[0], t[2] - t[0])) / 2
                for li, c in zip(p.loop_indices, t):
                    pts[li] = c
            k = math.sqrt(a3 / max(a2, 1e-12)) * weights[o.name]
            arr = np.array(list(pts.values())) * k
            # Turn the island so its box is smallest, lying down.
            best = None
            for deg in range(0, 90, 5):
                c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
                r = arr @ np.array([[c, s], [-s, c]])
                e = np.ptp(r, axis=0)
                if best is None or e[0] * e[1] < best[0] - 1e-9:
                    best = (e[0] * e[1], r)
            r = best[1] - best[1].min(0)
            if np.ptp(r, axis=0)[1] > np.ptp(r, axis=0)[0]:
                r = np.stack([r[:, 1], r[:, 0].max() - r[:, 0]], 1)
            isl.append((o.name, list(pts), r, np.ptp(r, axis=0)))
    isl.sort(key=lambda i: (-round(i[3][1], 5), -round(i[3][0], 5), i[0], i[1][0]))
    y0, y1 = RESERVED
    pad = 6.0

    def lay(ppm):
        x, y, row, at = 4.0, float(y0), None, []
        for _, _, _, (w, hh) in isl:
            w, hh = w * ppm, hh * ppm
            if w > ATLAS - 8:
                return None
            if row is None or x + w > ATLAS - 4:
                if row is not None:
                    y += row + pad
                    x = 4.0
                row = hh
            if y + row > y1:
                return None
            at.append((x, y))
            x += w + pad
        return at
    lo, hi = 1.0, 400.0
    for _ in range(40):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if lay(mid) else (lo, mid)
    at = lay(lo)
    by = {o.name: o for o in objs}
    for (name, lis, r, _), (x, y) in zip(isl, at):
        d = by[name].data.uv_layers["UVMap"].data
        for li, c in zip(lis, r):
            d[li].uv = ((x + c[0] * lo) / ATLAS, (y + c[1] * lo) / ATLAS)
    return lo
