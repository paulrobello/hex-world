"""Shared builder for the townspeople `person_*` (PRD P6; docs/kit/town-contract.md "People";
owner-approved references assets-source/refs/townsfolk).

Frame: a person is authored in creature axes (x lateral, f forward, z up; metres) and placed in Blender
at (x, -f, z), so runtime (x, y, z) = (x, z, f): facing +z, +y up, the person's left at +x, origin on
the ground between the feet.

Shape: every part is a `Chart`, one analytic surface S(a, t) that already carries its modelled detail
(folds, lapels, lids, knuckles). S is the high poly. Each LOD samples S at its own columns and rows, so
joint loops stay where the contract wants them and nothing is decimated. A chart's UV island is a
rectangle whose axes are monotone functions of a and t, so every LOD maps a surface point to the same
texel. The maps are drawn on the island's own texel grid: S gives the position (for paint) and its
gradient the surface normal, which is written in LOD0's interpolated MikkTSpace frame. Only AO is
baked, by Cycles on LOD0, with limbs and torso baked apart so no shadow swings with a limb.

Another person reuses `Proportions`, `head_field`, `head_chart`, `ear`, `hand`, `sleeve`, `trousers`,
`shoe`, `loft_chart` (coats, skirts and aprons: a loft with a part-6 motion) and passes its own station
tables and paint; `finish_person` runs the atlas, the maps, the checks and the export.

Motion data, TEXCOORD_1 (Blender UV map `motion`): V = (part + 0.5) / 8, U = the weight of the part's
top joint. `check_person` reads it back from the exported GLB."""
import json
import math
import os
import pathlib

import bpy
import numpy as np

import _animals as an
import _fauna as fa
from lib import bake, collider, export, geom, materials, scene, uv

ATLAS, NORMAL_SIZE, ORM_SIZE, MASK_SIZE = 1024, 512, 512, 512
GUTTER, BORDER = 6, 4
LOD0_MAX, LOD1_RATIO, LOD2_RATIO = 3000, 0.5, 0.15
BODY, HEAD, LEG_L, LEG_R, ARM_L, ARM_R, HEM = range(7)
PART_CODES = {"body": 0, "head": 1, "leg_left": 2, "leg_right": 3, "arm_left": 4, "arm_right": 5, "hem": 6}
MIRROR_PART = {LEG_L: LEG_R, ARM_L: ARM_R}
SAMPLES, MARGIN = 64, 4

smoothstep = fa.smoothstep


# Small numeric helpers.

def pchip(knots, vals, x):
    """Monotone cubic interpolation of vals (n, k) at `knots`, clamped outside them."""
    k, v = np.asarray(knots, float), np.asarray(vals, float)
    if v.ndim == 1:
        return pchip(k, v[:, None], x)[..., 0]
    h = np.diff(k)[:, None]
    d = np.diff(v, axis=0) / h
    m = np.zeros_like(v)
    if len(k) > 2:
        w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
        same = d[:-1] * d[1:] > 0
        with np.errstate(divide="ignore", invalid="ignore"):
            m[1:-1] = np.where(same, (w1 + w2) / (w1 / d[:-1] + w2 / d[1:]), 0.0)
    m[0], m[-1] = d[0], d[-1]
    x = np.clip(np.asarray(x, float), k[0], k[-1])
    i = np.clip(np.searchsorted(k, x, side="right") - 1, 0, len(k) - 2)
    hh = h[i]
    s = ((x - k[i])[..., None]) / hh
    return ((1 + 2 * s) * (1 - s) ** 2 * v[i] + s * (1 - s) ** 2 * hh * m[i]
            + s * s * (3 - 2 * s) * v[i + 1] + s * s * (s - 1) * hh * m[i + 1])


def sexp(v, e):
    return np.sign(v) * np.abs(v) ** (2.0 / e)


def smin(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def smax(a, b, k):
    return -smin(-a, -b, k)


def ellipsoid(P, c, r):
    q = (P - np.array(c)) / np.array(r)
    k0 = np.linalg.norm(q, axis=-1)
    k1 = np.linalg.norm(q / np.array(r), axis=-1)
    return np.where(k1 > 1e-9, k0 * (k0 - 1.0) / np.maximum(k1, 1e-9), -min(r))


def cone(P, a, b, ra, rb):
    """Capsule from a to b whose radius runs from ra to rb."""
    a, b = np.array(a, float), np.array(b, float)
    d = b - a
    t = np.clip(((P - a) @ d) / (d @ d), 0, 1)
    return np.linalg.norm(P - a - t[..., None] * d, axis=-1) - (ra + (rb - ra) * t)


def sd_poly(x, y, poly):
    """Signed distance (negative inside) of points to a closed 2D polygon."""
    p = np.asarray(poly, float)
    d2 = np.full(np.shape(x), np.inf)
    inside = np.zeros(np.shape(x), bool)
    for i in range(len(p)):
        (ax, ay), (bx, by) = p[i], p[(i + 1) % len(p)]
        ex, ey = bx - ax, by - ay
        t = np.clip(((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey), 0, 1)
        d2 = np.minimum(d2, (x - ax - t * ex) ** 2 + (y - ay - t * ey) ** 2)
        if ay != by:
            inside ^= ((ay > y) != (by > y)) & (x < (y - ay) * ex / ey + ax)
    return np.where(inside, -1, 1) * np.sqrt(d2)


def sd_line(x, y, pts):
    """Distance to an open 2D polyline."""
    d2 = np.full(np.shape(x), np.inf)
    for (ax, ay), (bx, by) in zip(pts, pts[1:]):
        ex, ey = bx - ax, by - ay
        t = np.clip(((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey), 0, 1)
        d2 = np.minimum(d2, (x - ax - t * ex) ** 2 + (y - ay - t * ey) ** 2)
    return np.sqrt(d2)


def gauss(x, c, s):
    return np.exp(-((x - c) / s) ** 2)


def raised(sd, w):
    """1 inside a shape falling to 0 over w at its edge: a pressed cloth edge."""
    return smoothstep(w, -w, sd)


# Charts.

class Chart:
    """One analytic surface S(a, t).

    surf(a, t) -> (n, 3) creature-frame points of the detailed surface. a0..a1, t0..t1: its range.
    cols[lod], rows[lod]: sampled columns and rows; rows[lod] may be a function of the column, which is
    how the face gets more rows than the back of the head. A missing LOD leaves the part out there.
    motion(a, t, P) -> (part, U arrays). paint(a, t, P, cav) -> dict(rgb, rough, upper, lower, snow, wet).
    skip(a, t) -> bool: triangles left out (armholes). weight: texel density relative to the others.
    facing: a direction the surface looks in,
    for a chart that is no tube (the ear). loop(acc, lod, mirrored) -> the body vertex ids the limb's top edge is stitched to.
    mirror: also drawn mirrored to the right side, on the same island. eps: the finite-difference step
    (a, t) of the vertex normals. share: use another chart's island (the four fingers)."""

    def __init__(self, name, surf, a, t, cols, rows, motion, paint, weight=1.0, mirror=False, skip=None,
                 eps=None, share=None, outward=1, group="torso", weld=True, density_a=None, loop=None,
                 facing=None):
        self.name, self.surf, self.paint, self.weight, self.mirror = name, surf, paint, weight, mirror
        (self.a0, self.a1), (self.t0, self.t1) = a, t
        self.cols, self.rows, self.motion, self.skip = cols, rows, motion, skip
        self.eps = eps or ((self.a1 - self.a0) * 0.01, (self.t1 - self.t0) * 0.01)
        self.share, self.outward, self.group, self.weld = share, outward, group, weld
        self.density_a, self.loop, self.facing = density_a, loop, facing
        self._tables()

    def _tables(self, n=97, m=97):
        a = np.linspace(self.a0, self.a1, n)
        t = np.linspace(self.t0, self.t1, m)
        A, T = np.meshgrid(a, t)
        P = self.surf(A.ravel(), T.ravel()).reshape(m, n, 3)
        da = np.linalg.norm(np.diff(P, axis=1), axis=2)
        dt = np.linalg.norm(np.diff(P, axis=0), axis=2)
        la = np.percentile(da, 80, axis=0)
        lt = np.percentile(dt, 80, axis=1)
        if self.density_a is not None:
            la = la * self.density_a((a[1:] + a[:-1]) / 2)
        la, lt = np.maximum(la, la.max() * 0.05), np.maximum(lt, lt.max() * 0.05)
        self.ka, self.kt = a, t
        self.ua = np.concatenate([[0], np.cumsum(la)])
        self.vt = np.concatenate([[0], np.cumsum(lt)])

    def size(self):
        return self.ua[-1] * self.weight, self.vt[-1] * self.weight

    def um(self, a):
        return np.interp(a, self.ka, self.ua) * self.weight

    def vm(self, t):
        return np.interp(t, self.kt, self.vt) * self.weight

    def inv(self, um, vm):
        return np.interp(um / self.weight, self.ua, self.ka), np.interp(vm / self.weight, self.vt, self.kt)

    def normal(self, a, t):
        """Smooth unit normal at the vertex scale (`eps`), outward."""
        ea, et = self.eps
        a, t = np.asarray(a, float), np.asarray(t, float)
        closed = self.closed()
        if closed:
            span = self.a1 - self.a0
            wrap = lambda x: self.a0 + (x - self.a0) % span  # noqa: E731
            da = self.surf(wrap(a + ea), t) - self.surf(wrap(a - ea), t)
        else:
            da = self.surf(np.minimum(a + ea, self.a1), t) - self.surf(np.maximum(a - ea, self.a0), t)
        dt = self.surf(a, np.minimum(t + et, self.t1)) - self.surf(a, np.maximum(t - et, self.t0))
        n = np.cross(da, dt) * self.sign()
        ln = np.linalg.norm(n, axis=1, keepdims=True)
        for i in np.nonzero(np.linalg.norm(da, axis=1) < 1e-9)[0]:  # a pole: the mean of the ring beside it
            ring = np.linspace(self.a0, self.a1, 17)[:-1]
            tt = t[i] + (3 * et if t[i] < (self.t0 + self.t1) / 2 else -3 * et)
            n[i] = self.normal(ring, np.full(16, tt)).mean(0)
            ln[i] = np.linalg.norm(n[i])
        return n / np.maximum(ln, 1e-12)

    def closed(self):
        if not hasattr(self, "_closed"):
            t = np.linspace(self.t0, self.t1, 9)
            d = self.surf(np.full(9, self.a0), t) - self.surf(np.full(9, self.a1), t)
            self._closed = bool(np.abs(d).max() < 1e-6)
        return self._closed

    def sign(self):
        """+1 when dS/da x dS/dt points away from the section's middle (times `outward`)."""
        if not hasattr(self, "_sign"):
            a = np.linspace(self.a0, self.a1, 25)[:-1]
            tot = 0.0
            for t in np.linspace(self.t0, self.t1, 9)[1:-1]:
                P = self.surf(a, np.full(24, t))
                da = np.gradient(P, axis=0)
                rad = P - P.mean(0) if self.facing is None else np.array(self.facing, float)
                dt = self.surf(a, np.full(24, t + (self.t1 - self.t0) * 1e-3)) - P
                tot += float((np.cross(da, dt) * rad).sum() / max(np.abs(np.cross(da, dt)).sum(), 1e-12))
            self._sign = self.outward * (1.0 if tot > 0 else -1.0)
        return self._sign


class Lip:
    """The turned-in edge of an open cloth chart: a strip from the edge (a or t fixed at `at`) to the
    edge moved by offset(P, N). It samples the parent's own texels beside the edge, so it needs no
    island. axis "t": along the columns at t = at; axis "a": along the rows at a = at."""

    def __init__(self, parent, axis, at, offset, uv_step, rng=None, lods=(0, 1), part_motion=None):
        self.parent, self.axis, self.at, self.offset = parent, axis, at, offset
        self.uv_step, self.rng, self.lods, self.part_motion = uv_step, rng, lods, part_motion


class Lining:
    """The inside of part of an open chart, seen when a hem swings: the chart's faces over cols x rows,
    turned over and set `inset` m in, on the chart's own texels (LOD0 only)."""

    def __init__(self, parent, cols, rows, inset=0.004):
        self.parent, self.cols, self.rows, self.inset = parent, cols, rows, inset


class MeshAcc:
    def __init__(self):
        self.v, self.n, self.part, self.u, self.key = [], [], [], [], {}
        self.f, self.fuv, self.fgroup, self.fisland = [], [], [], []

    def vert(self, p, n, part, u, weld):
        k = (round(p[0], 5), round(p[1], 5), round(p[2], 5)) if weld else None
        if weld and k in self.key:
            i = self.key[k]
            self.n[i] = self.n[i] + n
            if u == 0 or self.u[i] == 0:
                self.u[i] = 0.0
                if part != self.part[i]:
                    self.part[i] = BODY
            return i
        self.v.append(np.array(p, float))
        self.n.append(np.array(n, float))
        self.part.append(part)
        self.u.append(u)
        if weld:
            self.key[k] = len(self.v) - 1
        return len(self.v) - 1

    def tri(self, ids, uvs, group, island):
        if len(set(ids)) < 3:
            return
        a, b, c = (self.v[i] for i in ids)
        if np.linalg.norm(np.cross(b - a, c - a)) < 2e-9:
            return
        self.f.append(ids)
        self.fuv.append(uvs)
        self.fgroup.append(group)
        self.fisland.append(island)


class Atlas:
    def __init__(self, charts):
        rects = {c.name: c.size() for c in charts if not c.share}
        self.sig, self.place = an.pack(rects, size=ATLAS, gutter=GUTTER, border=BORDER)

    def uv(self, chart, a, t):
        x0, y0, rot = self.place[chart.share or chart.name]
        u, v = chart.um(a), chart.vm(t)
        if chart.share:
            src = chart.share_src
            u, v = u * src.size()[0] / chart.size()[0], v * src.size()[1] / chart.size()[1]
        if rot:
            u, v = v, u
        return (x0 + u * self.sig) / ATLAS, (y0 + v * self.sig) / ATLAS


def boundary_loop(acc, group, near):
    """Vertex ids of the hole edge of `group` whose points satisfy near(P): the open edges, in no order."""
    edges = {}
    for f, g in zip(acc.f, acc.fgroup):
        if g == group:
            for i in range(3):
                e = tuple(sorted((f[i], f[(i + 1) % 3])))
                edges[e] = edges.get(e, 0) + 1
    ids = {v for e, c in edges.items() if c == 1 for v in e}
    return sorted(v for v in ids if near(acc.v[v]))


def stitch(acc, chart, lod, atlas, ids, mir):
    """Joins the body vertices `ids` (U = 0) to the first drawn row of limb `chart` with triangles on the
    limb's own island, at t = t0. Loop vertices are ordered by their angle on the limb's t0 ring."""
    m = np.array([-1.0, 1.0, 1.0]) if mir else np.ones(3)
    cols = np.array(sorted(chart.cols[lod]), float)
    ta = min(_rows(chart, lod, cols[0]))
    fine = np.linspace(chart.a0, chart.a1, 721)[:-1]
    ring = chart.surf(fine, np.full(720, chart.t0))
    c = ring.mean(0)
    e1 = ring[0] - c
    e1 /= np.linalg.norm(e1)
    n = np.cross(ring[180] - c, ring[0] - c)
    n /= np.linalg.norm(n)
    e2 = np.cross(n, e1)
    ang = lambda Q: np.arctan2((Q - c) @ e2, (Q - c) @ e1)  # noqa: E731
    ra = np.unwrap(ang(ring))
    d = 1 if ra[-1] > ra[0] else -1
    L = []
    for v in ids:
        x = (ang(acc.v[v] * m) - ra[0]) * d % (2 * math.pi)
        L.append((chart.a0 + (chart.a1 - chart.a0) * float(np.interp(x, (ra - ra[0]) * d, np.arange(720) / 720)), v))
    span = chart.a1 - chart.a0
    k = min(range(len(L)), key=lambda i: min(L[i][0] - chart.a0, chart.a1 - L[i][0]))
    L[k] = (chart.a0, L[k][1])
    L.sort()
    L.append((chart.a1, L[0][1]))
    P = chart.surf(cols, np.full(len(cols), ta))
    N = chart.normal(cols, np.full(len(cols), ta))
    part, U = chart.motion(cols, np.full(len(cols), ta), P)
    part, U = np.broadcast_to(part, len(cols)), np.broadcast_to(U, len(cols))
    R = []
    for i in range(len(cols)):
        pt = MIRROR_PART.get(int(part[i]), int(part[i])) if mir else int(part[i])
        R.append((cols[i], acc.vert(P[i] * m, N[i] * 0, pt, float(U[i]), True)))
    i = j = 0
    tris = []
    while i < len(L) - 1 or j < len(R) - 1:
        if j == len(R) - 1 or (i < len(L) - 1 and L[i + 1][0] + L[i][0] <= R[j + 1][0] + R[j][0]):
            tris.append((L[i], L[i + 1], R[j], (0, 0, 1)))
            i += 1
        else:
            tris.append((L[i], R[j + 1], R[j], (0, 1, 1)))
            j += 1
    # Orientation: away from the limb's axis, taken from the limb's own ring.
    Lp, sc = [], 0.0
    for x, y, z, _ in tris:
        a, b, q = (acc.v[w[1]] * m for w in (x, y, z))
        mid = chart.normal(np.array([(x[0] + y[0] + z[0]) / 3]), np.array([ta]))[0]
        sc += float(np.cross(b - a, q - a) @ mid)
    flip = (sc < 0) != mir
    del span, Lp
    for x, y, z, row in tris:
        w = [(x, row[0]), (y, row[1]), (z, row[2])]
        if flip:
            w = [w[0], w[2], w[1]]
        acc.tri([q[0][1] for q in w], [atlas.uv(chart, q[0][0], ta if q[1] else chart.t0) for q in w],
                chart.group, chart.share or chart.name)


def _rows(chart, lod, a):
    r = chart.rows[lod]
    return sorted(r(a) if callable(r) else r)


def emit(acc, chart, lod, atlas):
    if lod not in chart.cols:
        return
    cols = sorted(chart.cols[lod])
    sides = (False, True) if chart.mirror else (False,)
    grid = []
    for a in cols:
        ts = np.array(_rows(chart, lod, a), float)
        aa = np.full(len(ts), float(a))
        P = chart.surf(aa, ts)
        N = chart.normal(aa, ts)
        part, U = chart.motion(aa, ts, P)
        uvs = [atlas.uv(chart, a, t) for t in ts]
        grid.append((a, ts, P, N, np.broadcast_to(part, len(ts)), np.broadcast_to(U, len(ts)), uvs))
    sgn = chart.sign()
    for mir in sides:
        m = np.array([-1.0, 1.0, 1.0]) if mir else np.ones(3)
        vid = []
        for a, ts, P, N, part, U, uvs in grid:
            ids = []
            for i in range(len(ts)):
                pt = int(part[i])
                pt = MIRROR_PART.get(pt, pt) if mir else pt
                ids.append(acc.vert(P[i] * m, N[i] * m, pt, float(U[i]), chart.weld))
            vid.append(ids)
        for j in range(len(grid) - 1):
            (a0, t0, P0, *_), (a1, t1, P1, *_) = grid[j], grid[j + 1]
            i, k = 0, 0
            while i < len(t0) - 1 or k < len(t1) - 1:
                if k == len(t1) - 1:
                    adv = 0
                elif i == len(t0) - 1:
                    adv = 1
                elif abs(t0[i + 1] - t1[k + 1]) < 1e-9:
                    adv = 0 if np.linalg.norm(P0[i + 1] - P1[k]) <= np.linalg.norm(P0[i] - P1[k + 1]) else 1
                else:
                    adv = 0 if t0[i + 1] < t1[k + 1] else 1
                if adv == 0:
                    tri = [(j, i), (j + 1, k), (j, i + 1)]
                    i += 1
                else:
                    tri = [(j, i), (j + 1, k), (j + 1, k + 1)]
                    k += 1
                if chart.skip:
                    ca = sum(grid[c][0] for c, _ in tri) / 3
                    ct = sum(grid[c][1][r] for c, r in tri) / 3
                    if chart.skip(ca, ct):
                        continue
                if (sgn > 0) == mir:  # tri is (a, a + da, a + dt): normal along +da x dt
                    tri = [tri[0], tri[2], tri[1]]
                acc.tri([vid[c][r] for c, r in tri], [grid[c][6][r] for c, r in tri],
                        chart.group, chart.share or chart.name)


def emit_lip(acc, lip, lod, atlas):
    c = lip.parent
    if lod not in lip.lods or lod not in c.cols:
        return
    if lip.axis == "t":
        s = np.array(sorted(c.cols[lod]), float)
        a, t = s, np.full(len(s), float(lip.at))
        a2, t2 = a, t + lip.uv_step
    else:
        s = np.array(_rows(c, lod, lip.at), float)
        if lip.rng:
            s = s[(s >= lip.rng[0] - 1e-9) & (s <= lip.rng[1] + 1e-9)]
        a, t = np.full(len(s), float(lip.at)), s
        a2, t2 = a + lip.uv_step, t
    P, N = c.surf(a, t), c.normal(a, t)
    Q = P + lip.offset(P, N)
    part, U = c.motion(a, t, P)
    part, U = np.broadcast_to(part, len(s)), np.broadcast_to(U, len(s))
    along = np.gradient(P, axis=0)
    fn = np.cross(along, Q - P)
    fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
    inward = np.sign((fn * N).sum(1))
    # The strip faces away from the cloth it closes: out past the edge.
    ref = P - c.surf(a2, t2)
    sg = np.where((fn * ref).sum(1) >= 0, 1.0, -1.0)
    sg = 1.0 if sg.sum() >= 0 else -1.0
    del inward
    fn = fn * sg
    for mir in ((False, True) if c.mirror else (False,)):
        m = np.array([-1.0, 1.0, 1.0]) if mir else np.ones(3)
        ids = []
        for i in range(len(s)):
            pt = int(part[i])
            pt = MIRROR_PART.get(pt, pt) if mir else pt
            e = acc.vert(P[i] * m, (fn[i] + 0.6 * N[i]) * m, pt, float(U[i]), False)
            q = acc.vert(Q[i] * m, fn[i] * m, pt, float(U[i]), False)
            ids.append((e, q))
        ue = [atlas.uv(c, a[i], t[i]) for i in range(len(s))]
        uq = [atlas.uv(c, a2[i], t2[i]) for i in range(len(s))]
        for i in range(len(s) - 1):
            for tri, tuv in (([ids[i][0], ids[i + 1][0], ids[i + 1][1]], [ue[i], ue[i + 1], uq[i + 1]]),
                             ([ids[i][0], ids[i + 1][1], ids[i][1]], [ue[i], uq[i + 1], uq[i]])):
                x, y, z = (acc.v[k] for k in tri)
                if np.cross(y - x, z - x) @ (fn[i] * m) < 0:
                    tri, tuv = [tri[0], tri[2], tri[1]], [tuv[0], tuv[2], tuv[1]]
                acc.tri(tri, tuv, c.group, c.share or c.name)


def emit_lining(acc, ln, lod, atlas):
    if lod != 0:
        return
    c = ln.parent
    for mir in ((False, True) if c.mirror else (False,)):
        m = np.array([-1.0, 1.0, 1.0]) if mir else np.ones(3)
        ids = []
        for a in ln.cols:
            t = np.array(ln.rows, float)
            aa = np.full(len(t), float(a))
            P, N = c.surf(aa, t), c.normal(aa, t)
            part, U = c.motion(aa, t, P)
            part, U = np.broadcast_to(part, len(t)), np.broadcast_to(U, len(t))
            ids.append([acc.vert((P[i] - N[i] * ln.inset) * m, -N[i] * m,
                                 MIRROR_PART.get(int(part[i]), int(part[i])) if mir else int(part[i]), float(U[i]), False)
                        for i in range(len(t))])
        for j in range(len(ln.cols) - 1):
            for i in range(len(ln.rows) - 1):
                for q in (((j, i), (j + 1, i), (j + 1, i + 1)), ((j, i), (j + 1, i + 1), (j, i + 1))):
                    x, y, z = (acc.v[ids[a][b]] for a, b in q)
                    if np.cross(y - x, z - x) @ acc.n[ids[q[0][0]][q[0][1]]] < 0:
                        q = (q[0], q[2], q[1])
                    acc.tri([ids[a][b] for a, b in q], [atlas.uv(c, ln.cols[a], ln.rows[b]) for a, b in q],
                            "lining", c.share or c.name)


def to_object(acc, name, mat, groups=None):
    """Mesh object of the accumulated triangles (optionally only of some chart groups)."""
    keep = [i for i in range(len(acc.f)) if groups is None or acc.fgroup[i] in groups]
    used = sorted({v for i in keep for v in acc.f[i]})
    re = {v: k for k, v in enumerate(used)}
    me = bpy.data.meshes.new(name)
    me.from_pydata([fa.to_blender(*acc.v[v]) for v in used], [],
                   [[re[v] for v in acc.f[i][::-1]] for i in keep])  # creature axes to Blender is a reflection
    me.materials.append(mat)
    u0, u1 = me.uv_layers.new(name="UVMap"), me.uv_layers.new(name="motion")
    li = 0
    for i in keep:
        for k in (2, 1, 0):
            v = acc.f[i][k]
            u0.data[li].uv = acc.fuv[i][k]
            u1.data[li].uv = (acc.u[v], 1.0 - (acc.part[v] + 0.5) / 8)  # the exporter writes 1 - v
            li += 1
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.update()
    nn = []
    for v in used:
        n = acc.n[v] / max(np.linalg.norm(acc.n[v]), 1e-12)
        nn.append(fa.to_blender(*n))
    me.normals_split_custom_set_from_vertices(nn)
    me.uv_layers["UVMap"].active = True
    me.uv_layers["UVMap"].active_render = True
    return scene.link(bpy.data.objects.new(name, me))


# Map drawing.

def _blur(a, r):
    """Box blur of (h, w, k) by r texels, edges clamped, twice."""
    for _ in range(2):
        for ax in (0, 1):
            n = a.shape[ax]
            c = np.cumsum(np.concatenate([np.zeros_like(np.take(a, [0], ax)), a], ax), ax)
            i = np.arange(n)
            lo, hi = np.maximum(i - r, 0), np.minimum(i + r + 1, n)
            cnt = (hi - lo).reshape([-1 if k == ax else 1 for k in range(a.ndim)])
            a = (np.take(c, hi, ax) - np.take(c, lo, ax)) / cnt
    return a


def _frame(lod0, skip=()):
    """LOD0's interpolated tangent frame per texel: (covered, N, T, B sign), creature axes. skip: polygon
    indices left out (the mirrored copies and linings, which share the island of the drawn side)."""
    me = lod0.data
    me.calc_tangents(uvmap="UVMap")
    n = len(me.loops)
    uvd = np.empty(n * 2, np.float32)
    me.uv_layers["UVMap"].data.foreach_get("uv", uvd)
    nor, tan, sg = np.empty(n * 3, np.float32), np.empty(n * 3, np.float32), np.empty(n, np.float32)
    me.loops.foreach_get("normal", nor)
    me.loops.foreach_get("tangent", tan)
    me.loops.foreach_get("bitangent_sign", sg)
    uvd, nor, tan = uvd.reshape(-1, 3, 2) * ATLAS, nor.reshape(-1, 3, 3), tan.reshape(-1, 3, 3)
    sg = sg.reshape(-1, 3)
    N = np.zeros((ATLAS, ATLAS, 3), np.float32)
    T = np.zeros_like(N)
    S = np.zeros((ATLAS, ATLAS), np.float32)
    cov = np.zeros((ATLAS, ATLAS), bool)
    for k, (q, nn, tt, ss) in enumerate(zip(uvd, nor, tan, sg)):
        if k in skip:
            continue
        lo, hi = np.floor(q.min(0)).astype(int), np.ceil(q.max(0)).astype(int)
        lo, hi = np.maximum(lo, 0), np.minimum(hi, ATLAS)
        if (hi <= lo).any():
            continue
        xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
        (ax, ay), (bx, by), (cx, cy) = q
        d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(d) < 1e-9:
            continue
        l1 = ((by - cy) * (xs - cx) + (cx - bx) * (ys - cy)) / d
        l2 = ((cy - ay) * (xs - cx) + (ax - cx) * (ys - cy)) / d
        l3 = 1 - l1 - l2
        ok = (l1 >= -1e-5) & (l2 >= -1e-5) & (l3 >= -1e-5)
        ix, iy = xs[ok].astype(int), ys[ok].astype(int)
        new = ~cov[iy, ix]
        if not new.any():
            continue
        w = np.stack([l1[ok], l2[ok], l3[ok]], 1)[new]
        ix, iy = ix[new], iy[new]
        N[iy, ix], T[iy, ix], S[iy, ix] = w @ nn, w @ tt, ss[0]
        cov[iy, ix] = True
    me.free_tangents()
    conv = lambda a: np.stack([a[..., 0], -a[..., 1], a[..., 2]], -1)  # noqa: E731
    return cov, conv(N), conv(T), S


def paint_maps(piece, lod0, acc, charts, atlas, out_dir, ao):
    """Writes the four maps. ao: (ATLAS, ATLAS) or None. Returns statistics."""
    n = ATLAS * ATLAS
    rgb = np.zeros((ATLAS, ATLAS, 3), np.float32)
    ch = {k: np.zeros((ATLAS, ATLAS), np.float32) for k in ("rough", "upper", "lower", "snow", "wet", "cav", "flat")}
    ch["ao"] = np.ones((ATLAS, ATLAS), np.float32)
    HN = np.zeros((ATLAS, ATLAS, 3), np.float32)
    have = np.zeros((ATLAS, ATLAS), bool)
    stats = {}
    for c in charts:
        if c.share:
            continue
        x0, y0, rot = atlas.place[c.name]
        w, h = c.size()
        w, h = w * atlas.sig, h * atlas.sig
        if rot:
            w, h = h, w
        W, H = int(math.ceil(w)), int(math.ceil(h))
        X, Y = np.meshgrid(np.arange(W) + 0.5, np.arange(H) + 0.5)
        um, vm = (Y, X) if rot else (X, Y)
        a, t = c.inv(um.ravel() / atlas.sig, vm.ravel() / atlas.sig)
        P = c.surf(a, t)
        G = P.reshape(H, W, 3)
        gx, gy = np.gradient(G, axis=1), np.gradient(G, axis=0)
        nn = np.cross(gx, gy) if not rot else np.cross(gy, gx)
        nn = nn * c.sign()
        ln = np.linalg.norm(nn, axis=2, keepdims=True)
        nn = nn / np.maximum(ln, 1e-12)
        # Cavity: how far the surface sits below its own blurred self, in metres (positive in creases).
        r = max(2, int(0.006 * c.weight * atlas.sig))
        cav = ((_blur(G, r) - G) * nn).sum(2)
        wide = ((_blur(G, 3 * r) - G) * nn).sum(2)
        cv = cav if c.group in ("head", "hand") else cav + 0.30 * wide
        out = c.paint(a, t, P, cv.ravel())
        ys, xs = slice(y0, y0 + H), slice(x0, x0 + W)
        rgb[ys, xs] = out["rgb"].reshape(H, W, 3)
        for k in ("rough", "upper", "lower", "snow", "wet", "flat", "ao"):
            ch[k][ys, xs] = np.broadcast_to(np.asarray(out.get(k, 1.0 if k == "ao" else 0.0), np.float32), H * W).reshape(H, W)
        ch["cav"][ys, xs] = cav
        HN[ys, xs] = nn
        have[ys, xs] = True
    # Garment texels: neutral grey, linear mean 0.5 over each garment.
    lin = lambda s: np.where(s <= 0.04045, s / 12.92, ((s + 0.055) / 1.055) ** 2.4)  # noqa: E731
    enc = lambda v: np.where(v <= 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)  # noqa: E731
    mirrored = {c.name for c in charts if c.mirror}
    skip = {i for i, f in enumerate(acc.f) if acc.fgroup[i] == "lining"
            or (acc.fisland[i] in mirrored and sum(acc.v[k][0] for k in f) < 0)}
    cov, N, T, S = _frame(lod0, skip)
    nl = N / np.maximum(np.linalg.norm(N, axis=2, keepdims=True), 1e-9)
    # Where the surface collapses to a line or a point it has no normal of its own: LOD0's stands in.
    flat = np.where(np.linalg.norm(HN, axis=2) < 0.5, 1.0, ch["flat"])[..., None]
    stats["degenerateNormalTexels"] = int((cov & (flat[..., 0] == 1.0) & (ch["flat"] < 1.0)).sum())
    HN = HN * (1 - flat) + nl * flat
    for k in ("upper", "lower"):
        sel = ch[k] > 0.5
        g = lin(rgb[sel].mean(1))
        use = sel & cov
        for _ in range(4):
            g = np.clip(g * 0.5 / lin(rgb[use].mean(1)).mean() if _ == 0 else g, 0.02, 0.98)
        rgb[sel] = enc(g)[:, None]
        m = float(lin(rgb[use][:, 0]).mean())
        rgb[sel] = enc(np.clip(g * 0.5 / m, 0.02, 1.0))[:, None]
        stats[f"{k}LinearMean"] = round(float(lin(rgb[use][:, 0]).mean()), 4)
    B = -np.cross(N, T) * S[..., None]  # Blender's bitangent, seen through the reflection
    M = np.stack([T, B, N], -1)[cov]
    ts = np.linalg.solve(M.astype(np.float64), HN[cov].astype(np.float64)[..., None])[..., 0]
    ts /= np.linalg.norm(ts, axis=1, keepdims=True)
    assert np.isfinite(ts).all(), f"{int((~np.isfinite(ts)).any(1).sum())} texels without a normal"
    stats["normalZ"] = {"p01": round(float(np.percentile(ts[:, 2], 1)), 3), "mean": round(float(ts[:, 2].mean()), 4)}
    ts[:, 2] = np.maximum(ts[:, 2], 0.25)
    ts /= np.linalg.norm(ts, axis=1, keepdims=True)
    nrm = np.ones((n, 4), np.float32)
    nrm[:, :3] = (0.5, 0.5, 1.0)
    nrm.reshape(ATLAS, ATLAS, 4)[cov, :3] = ts * 0.5 + 0.5
    idx = np.where(cov.ravel(), np.arange(n), -1)
    fill = fa.fill_index(idx, ATLAS, ATLAS)
    fill2 = np.where(have.ravel(), np.arange(n), fill)  # painted island texels keep their own paint
    cavity = np.clip(1.0 - ch["cav"] * 75.0, 0.55, 1.0)
    AO = np.ones((ATLAS, ATLAS), np.float32) if ao is None else ao
    AO = (AO * cavity * ch["ao"]).ravel()[fill]
    alb = np.ones((n, 4), np.float32)
    alb[:, :3] = rgb.reshape(-1, 3)[fill2]
    orm = np.ones((n, 4), np.float32)
    orm[:, 0], orm[:, 1], orm[:, 2] = AO, ch["rough"].ravel()[fill2], ch["lower"].ravel()[fill2]
    o = pathlib.Path(out_dir)
    bake.write_png(ATLAS, alb, str(o / f"{piece}.albedo.png"), non_color=False)
    down = lambda px, s, r=False: px if s == ATLAS else an._down(px, ATLAS, s, renormal=r)  # noqa: E731
    bake.write_png(NORMAL_SIZE, down(nrm[fill], NORMAL_SIZE, True), str(o / f"{piece}.normal.png"))
    bake.write_png(ORM_SIZE, down(orm, ORM_SIZE), str(o / f"{piece}.orm.png"))
    f = ATLAS // MASK_SIZE
    dn = lambda v: v.ravel()[fill2].reshape(MASK_SIZE, f, MASK_SIZE, f).mean(axis=(1, 3)).ravel()  # noqa: E731
    bake.make_masks(MASK_SIZE, dn(ch["snow"]), dn(ch["wet"]), dn(ch["upper"]), None, str(o / f"{piece}.masks.png"))
    lum = rgb[cov].mean(1)
    vis = (AO.reshape(ATLAS, ATLAS))[cov]
    stats.update({"albedoLuma": {"mean": round(float(lum.mean()), 4), "p05": round(float(np.percentile(lum, 5)), 4)},
                  "coverage": round(float(cov.mean()), 4),
                  "ao": {"mean": round(float(vis.mean()), 4), "p05": round(float(np.percentile(vis, 5)), 4)}})
    return stats


def bake_ao(piece, acc, charts, atlas, mat, out_dir, dist):
    """Cycles AO of LOD0, limbs and torso apart (a limb's rest-pose shadow would swing with it). The
    trousers and the head see the torso, whose hem and collar shade them in every pose."""
    s = bpy.context.scene
    s.world = s.world or bpy.data.worlds.new(f"{piece}_world")
    s.world.light_settings.distance = dist
    bake.setup_cycles(samples=SAMPLES)
    out = np.zeros((ATLAS, ATLAS), np.float32)
    got = np.zeros((ATLAS, ATLAS), bool)
    shared = {g for g in acc.fgroup}
    # Mirrored copies overlap the left ones in UV: bake only triangles on the left (x >= 0) there.
    for grp, occ in ((("torso",), ("head", "pelvis")), (("head",), ("torso",)), (("arm",), ()),
                     (("hand",), ("arm",)), (("pelvis", "leg"), ("torso",)), (("shoe",), ("leg",))):
        if not set(grp) & shared:
            continue
        sub = MeshAcc()
        sub.v, sub.n, sub.part, sub.u = acc.v, acc.n, acc.part, acc.u
        for i, f in enumerate(acc.f):
            side = sum(acc.v[k][0] for k in f)
            if acc.fgroup[i] in grp and (acc.fgroup[i] in ("torso", "head", "pelvis") and not acc.fisland[i].startswith("ear")
                                         or side > 0):
                sub.f.append(f)
                sub.fuv.append(acc.fuv[i])
                sub.fgroup.append(acc.fgroup[i])
                sub.fisland.append(acc.fisland[i])
        low = to_object(sub, f"{piece}_ao_{grp[0]}", mat)
        others = [to_object(acc, f"{piece}_occ_{g}", mat, (g,)) for g in occ]
        img = bake.new_image(f"{piece}.ao.{grp[0]}", ATLAS, non_color=True)
        bake.bake_to(low, "AO", img, margin=0, occluders=others)
        p = bake.save_png(img, str(pathlib.Path(out_dir) / f"{piece}.ao.tmp.png"))
        px = bake.load_png(p)[1]
        os.remove(p)
        v = px[:, 0].reshape(ATLAS, ATLAS)
        m = _frame(low)[0]
        take = m & ~got
        out[take] = v[take]
        got |= take
        for ob in (low, *others):
            bpy.data.objects.remove(ob, do_unlink=True)
    return fill_buried(out, got, charts, atlas)


def fill_buried(ao, got, charts, atlas, dark=0.42, grow=5, soft=3):
    """Texels one part hides inside another (a palm under its fingers, the shirt under its collar) bake to
    about 0 with a ragged edge that follows the intersecting triangles, and the coarser LODs show some of
    them. Each takes the AO of the nearest open texel of its own island, `grow` texels clear of the edge,
    and the whole island is then softened by `soft` texels. Real contact shade is in the charts' `ao` paint."""
    out = np.ones_like(ao)
    for c in charts:
        if c.share:
            continue
        x0, y0, rot = atlas.place[c.name]
        w, h = (int(math.ceil(v * atlas.sig)) for v in c.size())
        w, h = (h, w) if rot else (w, h)
        A, bad = ao[y0:y0 + h, x0:x0 + w].copy(), None
        bad = (A < dark) | ~got[y0:y0 + h, x0:x0 + w]
        for _ in range(grow):
            b = bad.copy()
            b[1:] |= bad[:-1]
            b[:-1] |= bad[1:]
            b[:, 1:] |= bad[:, :-1]
            b[:, :-1] |= bad[:, 1:]
            bad = b
        if bad.all():
            continue
        while bad.any():
            for ax, d in ((0, 1), (0, -1), (1, 1), (1, -1)):
                nb, ok = np.roll(A, d, ax), np.roll(~bad, d, ax)
                edge = [slice(None)] * 2
                edge[ax] = 0 if d == 1 else -1
                ok[tuple(edge)] = False
                take = bad & ok
                A[take], bad[take] = nb[take], False
        out[y0:y0 + h, x0:x0 + w] = _blur(A[..., None], soft)[..., 0]
    return out


# Body parts.

def march(sdf, O, D, r0, r1, steps=40):
    """Distance along unit rays O + r D to the outer surface of sdf (negative inside), from outside in."""
    r = np.full(len(D), float(r1))
    for _ in range(steps):
        d = sdf(O + r[:, None] * D)
        r = np.maximum(r - 0.8 * d, r0)
        if np.abs(d).max() < 2e-5:
            break
    return r


class Head:
    """A head as a signed distance field seen from one centre O: S(a, t) with a the heading (0 the face,
    + the left), t 0 at `el_top` under the hat to 1 at the neck's foot (z = neck_z). `sdf(P)` is the
    sculpt; relief(P) is added along the ray (hair). The sculpt is then scaled by `scale` (x, f, z) about
    `pin`; `features(P)` takes a finished point back to the sculpt's own coordinates."""

    def __init__(self, sdf, O, el_top, neck_z, neck_r, relief=None, scale=(1, 1, 1), pin=(0, 0, 0)):
        self.scale, self.pin = np.array(scale, float), np.array(pin, float)
        self.sdf, self.O, self.el_top, self.neck_z, self.neck_r, self.relief = (
            sdf, np.array(O, float), el_top, neck_z, neck_r, relief)

    def el(self, a, t):
        bot = np.arctan2(self.neck_z - self.O[2], self.neck_r(a))
        return self.el_top + (bot - self.el_top) * t

    def t_of(self, a, el):
        bot = float(np.arctan2(self.neck_z - self.O[2], self.neck_r(np.array([a]))[0]))
        return (el - self.el_top) / (bot - self.el_top)

    def surf(self, a, t):
        a, t = np.asarray(a, float), np.asarray(t, float)
        el = self.el(a, t)
        D = np.stack([np.sin(a) * np.cos(el), np.cos(a) * np.cos(el), np.sin(el)], 1)
        out = np.empty((len(a), 3))
        for i in range(0, len(a), 60000):
            s = slice(i, i + 60000)
            r = march(self.sdf, self.O, D[s], 0.02, 0.24)
            P = self.O + r[:, None] * D[s]
            if self.relief:
                P = P + self.relief(P)[:, None] * D[s]
            out[s] = P
        return self.place(out)

    def place(self, P):
        return self.pin + (P - self.pin) * self.scale

    def features(self, P):
        return self.pin + (P - self.pin) / self.scale


def face_sdf(f):
    """Signed distance of a head and neck from the feature table `f` (creature axes, metres, the left
    half; mirrored). Keys: skull, face, nape, chin, cheek (centre, radii); jaw, brow, bridge, neck, lip_up,
    lip_low (a, b, ra, rb); tip, ala, nostril, muzzle, socket (centre, radii); eye (centre, radius)."""
    def sdf(P):
        Q = P.copy()
        Q[:, 0] = np.abs(Q[:, 0])
        d = smin(ellipsoid(Q, *f["skull"]), ellipsoid(Q, *f["face"]), 0.030)
        d = smin(d, ellipsoid(Q, *f["nape"]), 0.020)
        d = smin(d, cone(Q, *f["jaw"]), 0.022)
        d = smin(d, ellipsoid(Q, *f["chin"]), 0.018)
        d = smin(d, ellipsoid(Q, *f["cheek"]), 0.020)
        d = smin(d, ellipsoid(Q, *f["muzzle"]), 0.016)
        d = smin(d, cone(Q, *f["neck"]), 0.016)
        d = smin(d, cone(Q, *f["brow"]), 0.012)
        d = smax(d, -ellipsoid(Q, *f["socket"]), 0.012)
        nose = smin(cone(Q, *f["bridge"]), ellipsoid(Q, *f["tip"]), 0.008)
        nose = smin(nose, ellipsoid(Q, *f["ala"]), 0.004)
        nose = smax(nose, -ellipsoid(Q, *f["nostril"]), 0.003)
        d = smin(d, nose, 0.007)
        d = smin(d, cone(Q, *f["lip_up"]), 0.004)
        d = smin(d, cone(Q, *f["lip_low"]), 0.004)
        d = smax(d, -cone(Q, *f["mouth"]), 0.0025)
        c, r = f["eye"]
        e = np.linalg.norm(Q - np.array(c), axis=1)
        up, low = lid_lines(f, Q[:, 0])
        lid = np.maximum(smoothstep(up - 0.0006, up + 0.0008, Q[:, 2]), smoothstep(low + 0.0006, low - 0.0008, Q[:, 2]))
        return smin(d, e - r - 0.0017 * lid, 0.0025)
    return sdf


def lid_lines(f, X):
    """Heights of the upper and lower lid edges at lateral distance X (they meet at the eye corners)."""
    c, w, hu, hl = f["eye"][0], f["lids"][0], f["lids"][1], f["lids"][2]
    q = np.clip(1 - ((X - c[0]) / w) ** 2, 0, 1)
    tilt = 0.03 * (X - c[0])
    return c[2] + tilt + hu * q ** 0.6, c[2] + tilt - hl * q ** 0.7


class Tube:
    """A loft of superellipse rings along a path. knots: rows (t, cx, cf, cz, r1, r2, e); axes(t) -> the
    ring's two unit axes, each (n, 3). a runs 0..2 pi from +axis 1 toward +axis 2. relief(a, t, P) moves
    the surface out along the ring's radius."""

    def __init__(self, knots, axes, relief=None):
        k = np.array(knots, float)
        self.k, self.v, self.axes, self.relief = k[:, 0], k[:, 1:], axes, relief

    def surf(self, a, t):
        v = pchip(self.k, self.v, np.asarray(t, float))
        e1, e2 = self.axes(np.asarray(t, float))
        c, s = sexp(np.cos(a), v[:, 5]), sexp(np.sin(a), v[:, 5])
        P = v[:, :3] + e1 * (v[:, 3] * c)[:, None] + e2 * (v[:, 4] * s)[:, None]
        if self.relief:
            r = P - v[:, :3]
            ln = np.linalg.norm(r, axis=1, keepdims=True)
            P = P + r / np.maximum(ln, 1e-9) * self.relief(a, t, P)[:, None]
        return P


TAU = 2 * math.pi


def ring_cols(n, start=0.0):
    return [start + TAU * i / n for i in range(n + 1)]


def bent_axes(knots):
    """Ring axes of a sleeve: axis 1 is forward, axis 2 turns from up (0 deg) to outward (90 deg)."""
    k = np.array(knots, float)

    def axes(t):
        th = np.radians(pchip(k[:, 0], k[:, 1], t))
        z = np.zeros_like(th)
        return np.stack([z, z + 1, z], 1), np.stack([np.sin(th), z, np.cos(th)], 1)
    return axes


def curled(base, d, palm, lengths, bends, radii):
    """A finger's knots and axes: phalanges of `lengths` from `base` along d, each turned toward `palm`
    by the cumulative `bends` (degrees), radii (one more than the lengths), closed at the tip."""
    base, d, palm = (np.array(x, float) for x in (base, d, palm))
    d /= np.linalg.norm(d)
    palm = palm - d * (palm @ d)
    palm /= np.linalg.norm(palm)
    side = np.cross(d, palm)
    pts, dirs = [base], []
    for ln, b in zip(lengths, bends):
        v = d * math.cos(math.radians(b)) + palm * math.sin(math.radians(b))
        dirs.append(v)
        pts.append(pts[-1] + v * ln)
    n = len(pts)
    rows, up = [], []
    for i, p in enumerate(pts):
        v = dirs[min(i, n - 2)] + (dirs[max(i - 1, 0)] if 0 < i < n - 1 else 0)
        v = v / np.linalg.norm(v)
        rows.append((i, *p, radii[i], radii[i], 2.0))
        up.append(np.cross(v, side))
    tip = pts[-1] + dirs[-1] * radii[-1] * 0.75
    rows.append((n - 0.45, *(pts[-1] + dirs[-1] * radii[-1] * 0.5), radii[-1] * 0.72, radii[-1] * 0.72, 2.0))
    rows.append((n - 0.2, *tip, 0.0, 0.0, 2.0))
    up += [up[-1], up[-1]]
    k, U = np.array([r[0] for r in rows], float), np.array(up)

    def axes(t):
        u = np.stack([np.interp(t, k, U[:, j]) for j in range(3)], 1)
        u /= np.linalg.norm(u, axis=1, keepdims=True)
        return np.broadcast_to(side, u.shape), u
    return rows, axes


def const_motion(part, u=1.0):
    return lambda a, t, P: (np.full(len(P), part), np.full(len(P), float(u)))


class Coat:
    """A garment round the trunk: rings of a station table (z key, half width, front, back, centre f,
    exponent, side z, front z, back z), so the upper rings can climb over the shoulders to the neck.
    phi 0 is the front, + the left. inset shrinks it (a shirt or lining under the cloth)."""

    def __init__(self, stations):
        k = np.array(stations, float)
        self.k, self.v = k[:, 0], k[:, 1:]

    def at(self, phi, t, inset=0.0):
        v = pchip(self.k, self.v, np.asarray(t, float))
        s, c = np.sin(phi), np.cos(phi)
        w, fr, bk, cf, e = v[:, 0] - inset, v[:, 1] - inset, v[:, 2] - inset, v[:, 3], v[:, 4]
        x = w * sexp(s, e)
        f = cf + np.where(c >= 0, fr, bk) * sexp(c, e)
        ws, wf, wb = s * s, np.maximum(c, 0) ** 2, np.minimum(c, 0) ** 2
        z = ws * v[:, 5] + wf * v[:, 6] + wb * v[:, 7]
        return np.stack([x, f, z], 1)

    def phi_of_x(self, x, t):
        v = pchip(self.k, self.v, np.asarray(t, float))
        return np.arcsin(np.clip((x / v[:, 0]) ** (v[:, 4] / 2), 0, 1))


# Checks and export.

def check_person(glb_path, piece, rig):
    """The contract, read back from the exported GLB on every LOD. Returns per-LOD counts."""
    js, acc = an._glb(glb_path)
    rep = {}
    for lv in range(3):
        mesh = next(m for m in js["meshes"] if m["name"] == f"{piece}_lod{lv}")
        assert len(mesh["primitives"]) == 1, f"{piece}_lod{lv}: more than one primitive"
        pr = mesh["primitives"][0]
        assert "TEXCOORD_1" in pr["attributes"], f"{piece}_lod{lv}: no TEXCOORD_1"
        mo, pos = acc(pr["attributes"]["TEXCOORD_1"]), acc(pr["attributes"]["POSITION"])
        ia = js["accessors"][pr["indices"]]
        bv = js["bufferViews"][ia["bufferView"]]
        data = pathlib.Path(glb_path).read_bytes()
        jl = int.from_bytes(data[12:16], "little")
        off = 20 + jl + 8 + bv.get("byteOffset", 0) + ia.get("byteOffset", 0)
        idx = np.frombuffer(data, {5123: "<u2", 5125: "<u4"}[ia["componentType"]], ia["count"], off).reshape(-1, 3)
        k = np.floor(mo[:, 1] * 8).astype(int)
        assert np.abs(mo[:, 1] - (k + 0.5) / 8).max() < 1e-5 and k.min() >= 0 and k.max() <= 6, "part codes"
        assert (mo[:, 0] >= 0).all() and (mo[:, 0] <= 1).all()
        assert (mo[k == BODY, 0] == 0).all(), "a body vertex with a weight"
        lim = np.where((k >= LEG_L) & (k <= ARM_R), k, -1)[idx]
        for i, j in ((0, 1), (1, 2), (0, 2)):
            bad = (lim[:, i] >= 0) & (lim[:, j] >= 0) & (lim[:, i] != lim[:, j])
            assert not bad.any(), f"{piece}_lod{lv}: a triangle joins two limbs"
        for c in (LEG_L, LEG_R, ARM_L, ARM_R):
            sel = k == c
            assert sel.sum() > 5, f"{piece}_lod{lv}: part {c} has {sel.sum()} vertices"
            assert ((pos[sel, 0] > 0) == (c in (LEG_L, ARM_L))).all(), f"{piece}_lod{lv}: part {c} side"
            assert mo[sel, 0].max() == 1.0
        assert abs(pos[:, 1].min()) < 0.004, f"feet at {pos[:, 1].min()}"
        assert abs(pos[:, 1].max() - rig["height"]) < 0.02, f"{piece}_lod{lv}: top {pos[:, 1].max()}"
        loops = {}
        for nm, y, code, band in (("knee", rig["kneeY"], LEG_L, 0.075), ("elbow", rig["elbowY"], ARM_L, 0.06),
                                  ("ankle", rig["ankleY"], LEG_L, 0.055)):
            ys = np.sort(pos[(k == code) & (np.abs(pos[:, 1] - y) < band), 1])
            loops[nm] = int(1 + (np.diff(ys) > 0.012).sum()) if len(ys) else 0
        rep[f"lod{lv}"] = {"verts": int(len(pos)), "tris": int(len(idx)), "loops": loops,
                           "partVerts": {n: int((k == c).sum()) for n, c in PART_CODES.items()}}
    lp = rep["lod0"]["loops"]
    assert lp["knee"] >= 3 and lp["elbow"] >= 3 and lp["ankle"] >= 2, lp
    return rep


def finish_person(piece, charts, lips, rig, out_dir, generator, ao_dist=0.14):
    """Builds the LODs, the atlas, the maps and the export for one person."""
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    byname = {c.name: c for c in charts}
    for c in charts:
        if c.share:
            c.share_src = byname[c.share]
    mat = materials.pbr_material(f"{piece}_body", materials.srgb("#808080"), 0.7)
    atlas = Atlas(charts)
    lods, accs = [], []
    for lv in range(3):
        acc = MeshAcc()
        for c in charts:
            emit(acc, c, lv, atlas)
            if c.loop and lv in c.cols:
                for mir in ((False, True) if c.mirror else (False,)):
                    stitch(acc, c, lv, atlas, c.loop(acc, lv, mir), mir)
        for lp in lips:
            (emit_lining if isinstance(lp, Lining) else emit_lip)(acc, lp, lv, atlas)
        accs.append(acc)
        lods.append(to_object(acc, f"{piece}_lod{lv}", mat))
    tris = [geom.tri_count(o) for o in lods]
    per = {}
    for i in accs[0].fisland:
        per[i] = per.get(i, 0) + 1
    print(f"{piece}: tris {tris}; LOD0 per island {per}")
    assert tris[0] <= LOD0_MAX and tris[1] <= LOD1_RATIO * tris[0] and tris[2] <= LOD2_RATIO * tris[0], tris
    texel = uv.measure_texel_density(lods[0], ATLAS)
    dens = {c.name: round(c.weight * atlas.sig) for c in charts if not c.share}
    print(f"{piece}: texel {texel}; px/m per island {dens}")
    assert texel["median"] >= 256, texel
    ao = None if skip_bake else bake_ao(piece, accs[0], charts, atlas, mat, out_dir, ao_dist)
    stats = paint_maps(piece, lods[0], accs[0], charts, atlas, out_dir, ao)
    col = collider.collider_from(lods[2], "box", f"{piece}_collider")
    root = scene.empty(piece)
    root["person"] = json.dumps(rig, sort_keys=True)
    for o in (*lods, col):
        o.parent = root
    out = pathlib.Path(out_dir)
    glb = out / f"{piece}.glb"
    export.export_glb(root, str(glb))
    chk = check_person(glb, piece, rig)
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(
        str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
        device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=SAMPLES, marginPx=0, aoDistanceM=ao_dist,
        colourSource="numpy paint and normals from the parts' analytic high surface (no colour bake)",
        channels={"albedo": {"size": ATLAS, "colorspace": "srgb"},
                  "normal": {"size": NORMAL_SIZE, "colorspace": "linear"},
                  "orm": {"size": ORM_SIZE, "colorspace": "linear"},
                  "masks": {"size": MASK_SIZE, "colorspace": "linear"}},
        texelDensityPxPerM=texel, islandPxPerM=dens, packScalePxPerM=atlas.sig, bakeStats=stats, lodTris=tris,
        person=rig, personCheck=chk, skipped=skip_bake)
    print(f"{piece}: check {chk}; stats {stats}")
    return tris
