"""The swamp's dead wood (refs: assets-source/refs/swamp ref-3): the bare tree, the snapped tree, the hollow
stump, the mossy log and the root tangle. Scripted, no Cycles bake.

A trunk is one skin from its jagged rim to its root tips (`trunk`): its columns gather on five root crests,
so the roots flow out of the trunk instead of being stuck to it. Branches and bare roots are tubes. Every
hollow has an inner wall and a floor, because the play camera looks down into it.

One 1024 px atlas drawn in numpy (`atlas`), owned by dead_tree and borrowed by the others. Bottom to top:
FOOT, a trunk's lowest metre and a half with moss in the gullies between its roots; CLEAN, bare wood that a
trunk runs up and back down (`Spec.rows`), so no height shows a seam; BRANCH, a branch's half girth, with moss
on top near its root; LOG, a log's half girth from its underside to its mossy ridge; the moss, fungus and
broken-wood patches; and INNER, the rot in a hollow. FOOT, CLEAN and INNER wrap across the atlas."""
from __future__ import annotations

import math
import pathlib
import random
from dataclasses import dataclass

import bmesh
import bpy
import numpy as np
from mathutils import Vector

import _desert as de
from lib import materials, scene

ATLAS = 1024
SIZES = {"albedo": 1024, "normal": 512, "orm": 512, "masks": 256}
GAP = 8
FOOT = (0, 300)  # (first row, rows)
CLEAN = (300, 216)
BRANCH = (524, 84)
LOG = (616, 252)  # its mossy ridge lies beside the moss patch, so far mips blend moss with moss
MISC = (876, 84)
INNER = (968, 56)
MOSS_X, FUNGUS_X, END_X = (0, 620), (628, 150), (786, 238)  # (first column, columns) in MISC
ROOTS = 5  # roots per trunk: FOOT's moss tongues sit at fifths of its width
TONGUES = (0.82, 0.50, 0.74, 0.42, 0.64)  # how far up FOOT each gully's moss climbs
UP = Vector((0, 0, 1))
LIFT, LIFT_TRUNK = 0.55, 0.95  # how far normals lean to the sky (`lifted`)


# --- The atlas ---

def _streaks(h: int, w: int, rng: np.random.Generator, long: float = 1.0) -> list[np.ndarray]:
    """Grain running along the rows' axis (y), from broad to fine, wrapped in x."""
    t = 2 * h
    return [de.noise(t, w, a * long, b, rng)[:h] for a, b in ((260, 46), (170, 15), (110, 5.5), (60, 2.2))]


def _wood(h: int, w: int, rng: np.random.Generator, cracks: int, wander: float = 1.0) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """(colour, height in metres, ao) of weathered wood, grain along y: silver grey ridges, brown in the cracks."""
    pale, body, low, brown, deep = (de.srgb(c) for c in ("#a29e97", "#827e78", "#645f58", "#5c4636", "#33271e"))
    n = _streaks(h, w, rng)
    tone = np.clip(0.52 + 0.15 * n[0] + 0.16 * n[1] + 0.15 * n[2] + 0.07 * n[3], 0, 1)
    c = de.mix(de.mix(low, body, np.clip(tone * 2, 0, 1)), pale, np.clip(tone * 2 - 1, 0, 1))
    stain = de.smooth(de.noise(2 * h, w, 90, 60, rng)[:h] + 0.4 * n[1], 0.5, 1.9)
    c = de.mix(c, brown * 1.25, 0.42 * stain)
    height = 0.0060 * n[0] + 0.0034 * n[1] + 0.0013 * n[2] + 0.0003 * n[3]
    split = np.zeros((h, w), np.float32)
    for _ in range(cracks):
        x, y = rng.uniform(0, w), rng.uniform(-0.2 * h, h)
        ln, r, a = rng.uniform(0.2, 0.8) * 300, rng.uniform(1.2, 5.0), rng.normal(0, 0.03)
        steps = max(4, int(ln / 12))
        for s in range(steps):
            t = (s + 0.5) / steps
            q = (x + ln / steps * math.tan(a), y + ln / steps)
            for ox in (-w, 0, w):  # wrapped in x
                hit = de.stroke((h, w), (x + ox, y), (q[0] + ox, q[1]), r * math.sin(math.pi * t) + 0.3, r * math.sin(math.pi * min(1, t + 1 / steps)) + 0.3)
                if hit is not None:
                    (sy, sx), cov, _ = hit
                    split[sy, sx] = np.maximum(split[sy, sx], cov)
            x, y, a = q[0], q[1], a * 0.8 + rng.normal(0, 0.05) * wander
    near = np.clip(_blur(split, 7) * 2.6, 0, 1)
    c = de.mix(c, brown, 0.75 * near)
    c = de.mix(c, deep, 0.9 * split)
    return c, height - 0.014 * _blur(split, 2), 1 - 0.55 * split - 0.15 * near


def _blur(a: np.ndarray, r: float) -> np.ndarray:
    k = np.exp(-0.5 * (np.arange(-int(3 * r), int(3 * r) + 1) / r) ** 2)
    k /= k.sum()
    p = len(k) // 2
    a = np.apply_along_axis(lambda m: np.convolve(np.pad(m, p, "wrap"), k, "valid"), 1, a)
    return np.apply_along_axis(lambda m: np.convolve(np.pad(m, p, "edge"), k, "valid"), 0, a).astype(np.float32)


def _moss(h: int, w: int, rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """(colour, height) of the deep green moss: soft cushions with a fine nap."""
    dark, mid, tip = (de.srgb(c) for c in ("#262b11", "#434b1f", "#6b7536"))
    n = [de.noise(2 * h, 2 * w, k, k, rng)[:h, :w] for k in (70, 24, 8, 3)]
    tone = np.clip(0.47 + 0.10 * n[0] + 0.13 * n[1] + 0.11 * n[2] + 0.10 * n[3], 0, 1)
    c = de.mix(de.mix(dark, mid, np.clip(tone * 2, 0, 1)), tip, np.clip(tone * 2 - 1, 0, 1))
    return c, 0.010 + 0.007 * n[1] + 0.0035 * n[2] + 0.0012 * n[3]


def _grow(c, height, ao, cover, rng) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Lays moss over wood where `cover` (signed, 0 at the edge, about 1 well inside) says: the edge breaks
    into tufts over a green-stained rim, so it is never a line. Returns (colour, height, ao, moss share)."""
    h, w = c.shape[:2]
    tuft = 0.55 * de.noise(2 * h, 2 * w, 9, 9, rng)[:h, :w] + 0.45 * de.noise(2 * h, 2 * w, 3.5, 3.5, rng)[:h, :w]
    m = de.smooth(cover * 2.2 + 0.42 * tuft, -0.12, 0.42)
    stain = de.smooth(cover + 0.1 * tuft, -0.75, 0.15)
    mc, mh = _moss(h, w, rng)
    c = de.mix(c, c * de.srgb("#a3a66e") * 1.25, 0.75 * stain)
    c = de.mix(c, mc, m)
    rim = np.clip(m * (1 - m) * 4, 0, 1)
    return c * (1 - 0.16 * rim)[..., None], height * (1 - 0.7 * m) + mh * m, np.clip(ao * (1 - m) + m - 0.2 * rim, 0.3, 1), m


def _put(m: de.Maps, y: int, x: int, c, height, ao, px: tuple[float, float], moss=None, wrap: bool = False, snow: float = 1.0,
         pad: tuple[int, int] = (GAP // 2, GAP // 2)) -> None:
    """Writes a block at (row y, column x) with its rim repeated into the gutter rows below and above it.
    `px` is its density (px/m) along x and y."""
    h, w = c.shape[:2]
    gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 0.5 if wrap else np.gradient(height, axis=1)
    n = np.stack([-gx * px[0], -np.gradient(height, axis=0) * px[1], np.ones_like(height)], -1)
    n = n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5
    rows = np.clip(np.arange(-pad[0], h + pad[1]), 0, h - 1)
    side = 0 if wrap or w == ATLAS else GAP // 2
    cols = np.clip(np.arange(-side, w + side), 0, w - 1)
    keep = (cols * 0 + np.arange(-side, w + side) + x >= 0) & (np.arange(-side, w + side) + x < ATLAS)
    cols, x0 = cols[keep], max(0, x - side)
    at = (slice(y - pad[0], y - pad[0] + len(rows)), slice(x0, x0 + len(cols)))
    ix = np.ix_(rows, cols)
    m.albedo[(*at, slice(0, 3))], m.normal[at], m.ao[at] = np.clip(c, 0, 1)[ix], n[ix], np.broadcast_to(ao, (h, w))[ix]
    m.snow[at] = snow
    if moss is not None:
        m.rough[at] = (0.84 + 0.08 * moss)[ix]
        m.wet[at] = (0.5 + 0.3 * moss)[ix]


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#8d8880", 0.84)
    m.wet[:] = 0.5
    w = ATLAS
    # A trunk's foot and the bare wood above it are one drawing, so FOOT runs into CLEAN unbroken.
    rng = np.random.default_rng(811)
    h = FOOT[1] + CLEAN[1]
    c, hgt, ao = _wood(h, w, rng, 74)
    clean = np.arange(h)[:, None] >= FOOT[1] - 20
    y, u = np.mgrid[0:h, 0:w].astype(np.float32)
    y, u = (y + 0.5) / FOOT[1], (u + 0.5) / w * ROOTS
    k = np.floor(u + 0.5).astype(int) % ROOTS
    off = (u + 0.5) % 1 - 0.5  # 0 in the gully, half a unit at a root's crest
    lumps = de.noise(2 * h, w, 34, 30, rng)[:h]
    top = 0.30 + (np.take(np.array(TONGUES, np.float32), k) - 0.30) * np.clip(1 - (np.abs(off) / 0.36) ** 2.0, -1, 1)
    bare = de.smooth(np.abs(off), 0.16, 0.42) * (1 - de.smooth(y, 0.16, 0.40)) * 0.9  # the roots' own backs
    cover = np.where(clean, -9.0, np.minimum((top - y) * 1.9, 0.75) - bare + 0.19 * lumps)
    damp = np.clip(1 - de.smooth(y + 0.03 * lumps, 0.05, 0.42), 0, 1)
    c = de.mix(c, c * de.srgb("#8a7a64") * 1.1, 0.6 * damp)
    c, hgt, ao, ms = _grow(c, hgt, ao, cover, rng)
    _put(m, 0, 0, c, hgt, ao, (400, 195), ms, wrap=True, pad=(0, GAP // 2), snow=0.22)
    luma = float(c[FOOT[1]:].mean())
    # A log's half girth: x along it, y from the ground (0) to the ridge. The wood's grain runs along x.
    rng = np.random.default_rng(812)
    h = LOG[1]
    c, hgt, ao = _wood(w, h, rng, 26)
    c, hgt, ao = c.transpose(1, 0, 2), hgt.T, ao.T
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    y, x = (y + 0.5) / h, (x + 0.5) / w
    lumps, broad = de.noise(2 * h, w, 30, 40, rng)[:h], de.noise(1, w, 1, 90, rng)[0][None]
    line = 0.42 + 0.13 * broad + 1.3 * np.clip(np.abs(x - 0.47) - 0.27, 0, 1) ** 1.15 * 2.2
    cover = (y - line) * 2.4 + 0.20 * lumps
    c = de.mix(c, c * de.srgb("#8a7a64") * 1.1, 0.6 * (1 - de.smooth(y, 0.05, 0.4)))
    c, hgt, ao, ms = _grow(c, hgt, ao, cover, rng)
    _put(m, LOG[0], 0, c, hgt, ao * (0.55 + 0.45 * de.smooth(y, 0.0, 0.35)), (285, 250), ms)
    # A branch's half girth: x along it from the trunk, y from its underside to its top.
    rng = np.random.default_rng(813)
    h = BRANCH[1]
    c, hgt, ao = _wood(w, h, rng, 24, 0.5)
    c, hgt, ao = c.transpose(1, 0, 2), hgt.T, ao.T
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    y, x = (y + 0.5) / h, (x + 0.5) / w
    cover = (y - 0.62) * 2.0 - de.smooth(x, 0.08, 0.24) * 2.2 + 0.22 * de.noise(2 * h, w, 14, 22, rng)[:h]
    c, hgt, ao, ms = _grow(c * (1 + 0.10 * de.noise(2 * h, w, 5, 70, rng)[:h, :, None]), hgt * 0.8, ao, cover, rng)
    _put(m, BRANCH[0], 0, c, hgt, ao * (0.80 + 0.20 * de.smooth(y, 0.0, 0.5)), (300, 260), ms)
    # The rot inside a hollow: brown and streaked at the lip, dark but never black at the bottom.
    rng = np.random.default_rng(814)
    h = INNER[1]
    n = _streaks(h, w, rng, 0.5)
    v = (np.arange(h)[:, None] + 0.5) / h
    c = de.mix(de.srgb("#2c221b"), de.srgb("#7d6654"), np.clip(de.smooth(v, 0.1, 1.0) + 0.10 * n[1], 0, 1))
    c = c * (1 + 0.16 * n[1] + 0.12 * n[2])[..., None]
    _put(m, INNER[0], 0, c, 0.004 * n[1] + 0.002 * n[2], 0.35 + 0.55 * v, (300, 160), wrap=True, snow=0.35, pad=(GAP // 2, 0))
    # Patches: moss for rims and tops, a shelf fungus (x round its edge, y from its root to its rim), broken wood.
    rng = np.random.default_rng(815)
    c, hgt = _moss(MISC[1], MOSS_X[1], rng)
    _put(m, MISC[0], MOSS_X[0], c, hgt, 1.0, (270, 270), np.ones(c.shape[:2], np.float32), snow=0.9)
    c = np.empty((MISC[1], FUNGUS_X[1], 3), np.float32)
    v = (np.arange(MISC[1])[:, None] + 0.5) / MISC[1]
    g = de.noise(2 * MISC[1], FUNGUS_X[1], 5, 5, rng)[:MISC[1]]
    ring = 0.5 + 0.5 * np.sin(v * 26 + 0.7 * g)
    c[:] = de.mix(de.mix(de.srgb("#6d5342"), de.srgb("#94755d"), np.clip(ring * 0.6 + 0.15 * g + 0.2, 0, 1)), de.srgb("#d8c9b2"),
                  de.smooth(v + 0.02 * g, 0.66, 0.80) * np.ones_like(g))
    _put(m, MISC[0], FUNGUS_X[0], c, 0.0012 * ring + 0.0006 * g, 1.0, (270, 270))
    c, hgt, ao = _wood(MISC[1], END_X[1], rng, 34)
    c = de.mix(c, de.srgb("#8a6f58"), 0.35)
    _put(m, MISC[0], END_X[0], c, hgt, ao, (300, 300))
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"cleanWoodLuma": round(luma, 3)}


# --- Surfaces ---

def _grid(mesh: de.Mesh, pts: list[list[Vector]], uvs: list[list[tuple]], group: int, *, closed: bool, flip: bool = False,
          normals: list[list[Vector]] | None = None) -> list[list[Vector]]:
    """Quads over rows of points (counter-clockwise seen from outside, rows going up), smooth-shaded by the
    grid's own tangents. A `closed` row ends on a repeat of its first point."""
    n = normals or grid_normals(pts, closed, flip)
    for j in range(len(pts) - 1):
        for i in range(len(pts[0]) - 1):
            c = [(pts[b][a], tuple(x / ATLAS for x in uvs[b][a]), n[b][a]) for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]
            quad(mesh, c[::-1] if flip else c, group)
    return n


def quad(mesh: de.Mesh, c: list[tuple], group: int) -> None:
    """A quad split along its shorter diagonal, skipping a sliver too thin for a tangent."""
    if (c[0][0] - c[2][0]).length > (c[1][0] - c[3][0]).length:
        c = c[1:] + c[:1]
    for t in ((c[0], c[1], c[2]), (c[0], c[2], c[3])):
        tri(mesh, t, group)


def tri(mesh: de.Mesh, t, group: int) -> None:
    a, b, c = (x[0] for x in t)
    long = max((b - a).length, (c - b).length, (a - c).length)
    if (b - a).cross(c - a).length > 4e-4 * long:
        mesh.face(list(t), 0, group)


def grid_normals(pts: list[list[Vector]], closed: bool, flip: bool = False) -> list[list[Vector]]:
    rows, cols = len(pts), len(pts[0])
    out = []
    for j in range(rows):
        row = []
        for i in range(cols):
            if closed:
                a, b = pts[j][(i - 1) % (cols - 1)], pts[j][(i + 1) % (cols - 1)]
            else:
                a, b = pts[j][max(i - 1, 0)], pts[j][min(i + 1, cols - 1)]
            v = pts[min(j + 1, rows - 1)][i] - pts[max(j - 1, 0)][i]
            n = (b - a).cross(v)
            n = n.normalized() if n.length > 1e-9 else UP.copy()
            row.append(-n if flip else n)
        out.append(row)
    return out


def lifted(n: list[list[Vector]], up: float) -> list[list[Vector]]:
    """Normals leaned toward the sky: a wall turned from the sun gets sky light only and would draw near
    black. A trunk leans past the 0.55 where winter's snow starts to lie, so its rows carry little snow."""
    return [[(v + UP * up * max(0.0, 1 - abs(v.z))).normalized() for v in row] for row in n]


def _smooth(t: float, a: float = 0.0, b: float = 1.0) -> float:
    t = min(max((t - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


@dataclass
class Spec:
    """A trunk. `roots` are (azimuth in degrees, reach, half width); `rim` is the broken top's height at
    fractions round the trunk; `rows` maps height to atlas rows, folding back at CLEAN's ends."""
    height: float
    radius: tuple[float, float]  # above the flare, at the top
    flare: float  # height where the roots leave the trunk
    roots: list[tuple[float, float, float]]
    rim: list[tuple[float, float]]
    rows: list[tuple[float, float]]
    shaft: tuple[tuple[float, ...], ...]  # ring heights above the flare, per LOD
    bend: list[tuple[float, float, float]]  # the axis: (height, x, y)
    hollow: tuple[float, float] = (0.62, 0.7)  # inner radius as a share of the outer, depth (m)
    bury: float = 0.38
    fall: float = 2.9  # how steeply the roots drop from the trunk: lower is a longer, fuller flare
    web: float = 0.30  # how far the skin between two roots spreads, as a share of the radius
    lump: float = 0.05
    foot_row: float = 0.0  # the atlas row of the root tips
    moss_rim: bool = False
    seed: str = ""


def _table(rows: list[tuple[float, float]], x: float) -> float:
    for (x0, y0), (x1, y1) in zip(rows, rows[1:]):
        if x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return rows[-1][1]


def _axis(s: Spec, z: float) -> Vector:
    z = max(z, 0.0)
    pts = [(0.0, 0.0, 0.0), *s.bend]
    for a, b in zip(pts, pts[1:]):
        if z <= b[0]:
            t = (z - a[0]) / (b[0] - a[0])
            return Vector((a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 0))
    return Vector((pts[-1][1], pts[-1][2], 0))


def shaft_radius(s: Spec, z: float) -> float:
    t = min(max((z - s.flare) / (s.height - s.flare), 0), 1)
    return s.radius[0] + (s.radius[1] - s.radius[0]) * t ** 0.8


# A root's columns, as shares of its fifth of the girth: the gully before it, its left side, crest and right side.
COLUMNS = ((0.0, 0.20, 0.35, 0.5, 0.65, 0.80), (0.0, 0.26, 0.5, 0.74), (0.0, 0.5))
ROOT_RINGS = ((0.0, 0.14, 0.30, 0.47, 0.64, 0.82, 1.0), (0.0, 0.30, 0.62, 1.0), (0.0, 0.45, 1.0))


def _column(s: Spec, i: int, f: float) -> tuple[float, float]:
    """(angle on the shaft in radians, U in turns) of share f of root i's sector, gully to gully."""
    az = [math.radians(r[0]) for r in s.roots]
    here = az[i]
    before = (here - (here - az[i - 1]) % (2 * math.pi) / 2) if len(az) > 1 else here - math.pi
    after = here + (az[(i + 1) % len(az)] - here) % (2 * math.pi) / 2
    a = before + (here - before) * f * 2 if f <= 0.5 else here + (after - here) * (f * 2 - 1)
    return a, (i + f) / len(az)


def trunk(mesh: de.Mesh, s: Spec, lod: int, group: int = 1) -> dict:
    """The skin of a trunk. Returns its rim ring and radius function for the branches."""
    rnd = random.Random(s.seed)
    ph = [rnd.uniform(0, 6.28) for _ in range(6)]

    def lumpy(a: float, z: float) -> float:
        return 1 + s.lump * (math.sin(3 * a + ph[0] + 0.7 * z) * 0.6 + math.sin(5 * a + ph[1] - 0.9 * z) * 0.5 + math.sin(2 * a + ph[2] + 1.7 * z) * 0.5)

    cols = [(i, f) for i in range(len(s.roots)) for f in COLUMNS[lod]] + [(len(s.roots) - 1, 1.0)]
    pts, uvs = [], []
    arcs = [0.0]
    for q in reversed(ROOT_RINGS[lod]):  # tips first, so rows go up
        row, uv = [], []
        z_c = s.flare * (1 - q) ** s.fall + 0.11 * (1 - q * q) - s.bury * q ** 6 - 0.11 * (1 - _smooth(q, 0.0, 0.25))
        for i, f in cols:
            a, u = _column(s, i, f)
            az, reach, half = math.radians(s.roots[i][0]), s.roots[i][1], s.roots[i][2]
            r0 = shaft_radius(s, s.flare) * lumpy(a, s.flare)
            ring = Vector((math.cos(a), math.sin(a), 0)) * r0
            wave = 0.16 * math.sin(2.6 * q + ph[i % 6]) * q * q * (reach - r0)
            d = Vector((math.cos(az), math.sin(az), 0))
            t = Vector((-d.y, d.x, 0))
            rho = r0 + (reach - r0) * q ** 1.45
            b = _smooth(q, 0.0, 0.42)
            g = min(abs(f - 0.0), abs(f - 1.0))  # 0 in the gully
            if g < 1e-6:
                p = ring * (1 + s.web * _smooth(q, 0.0, 0.5))
                z = s.flare * (1 - q) ** (s.fall * 0.76) - (s.bury + 0.04) * _smooth(q, 0.15, 0.6)
            else:
                side = (f - 0.5) / 0.28  # about -1 and 1 at the root's sides
                w = half * (1 - 0.62 * q)
                out = d * rho + t * (side * w + wave)
                p = ring.lerp(out, b)
                z = z_c - b * abs(side) ** 2.0 * w * 1.25
            row.append(Vector((p.x, p.y, z)) + _axis(s, z))
            uv.append((u * ATLAS, 0.0))
        pts.append(row)
        uvs.append(uv)
        if len(pts) > 1:
            arcs.append(arcs[-1] + sum((x - y).length for x, y in zip(pts[-1], pts[-2])) / len(row))
    top_row = _table(s.rows, s.flare)
    for uv, arc in zip(uvs, arcs):
        for i, (x, _) in enumerate(uv):
            uv[i] = (x, s.foot_row + 0.5 + (top_row - s.foot_row) * arc / arcs[-1])
    rim_z = []
    for i, f in cols:
        x = (i + f) / len(s.roots) % 1.0
        ks = [*s.rim, (s.rim[0][0] + 1.0, s.rim[0][1])]
        rim_z.append(_table(ks, x if x >= ks[0][0] else x + 1.0))
    if lod == 2:  # keep the tall splinter, whatever columns are left
        k = max(range(len(cols) - 1), key=lambda n: rim_z[n])
        rim_z[k] = max(z for _, z in s.rim)
        rim_z[-1] = rim_z[0]
    rows = s.rows if lod < 2 or s.moss_rim else [s.rows[0], s.rows[1], (s.height, float(CLEAN[0] + CLEAN[1] - 1))]
    lowest = min(z for _, z in s.rim)
    for z in [*s.shaft[lod], None]:
        row, uv = [], []
        for (i, f), zr in zip(cols, rim_z):
            a, u = _column(s, i, f)
            h = zr if z is None else z
            r = shaft_radius(s, h) * lumpy(a, h)
            row.append(Vector((math.cos(a) * r, math.sin(a) * r, h)) + _axis(s, h))
            uv.append((u * ATLAS, _table(rows, h)))
        assert z is None or z < lowest, (s.seed, z, lowest)
        pts.append(row)
        uvs.append(uv)
    n = lifted(grid_normals(pts, True), LIFT_TRUNK)
    _grid(mesh, pts, uvs, group, closed=True, normals=n)
    # The hollow: a lip of broken wood, the inner wall and the floor.
    ratio, deep = s.hollow
    floor = lowest - deep
    rim = pts[-1]

    def inner(k: int, z: float, share: float) -> Vector:
        i, f = cols[k]
        a, _ = _column(s, i, f)
        r = shaft_radius(s, z) * lumpy(a, z) * share
        return Vector((math.cos(a) * r, math.sin(a) * r, z)) + _axis(s, z)
    us = [(i + f) / len(s.roots) * ATLAS for i, f in cols]
    lip = [inner(k, rim_z[k] - 0.05, ratio) for k in range(len(cols))]
    if lod == 2:
        c = sum(rim[:-1], Vector()) / (len(cols) - 1) - UP * 0.12
        for k in range(len(cols) - 1):
            tri(mesh, [(p, (x / ATLAS, (INNER[0] + y) / ATLAS), UP) for p, x, y in
                       ((rim[k], us[k], 40), (rim[k + 1], us[k + 1], 40), (c, us[k], 12))], group + 1)
        return {"rim": rim}
    lip_n = [[(n[-1][k] * 0.4 + UP).normalized() for k in range(len(cols))]] * 2
    if s.moss_rim:
        rows_ = MISC[0] + 6.0, MISC[0] + 62.0
        lu = [6 + (MOSS_X[1] - 12) * abs((x / ATLAS * 2) % 2 - 1) for x in us]
    else:
        rows_ = MISC[0] + 8.0, MISC[0] + 50.0
        lu = [END_X[0] + 6 + (END_X[1] - 12) * abs((x / ATLAS * 2) % 2 - 1) for x in us]
    _grid(mesh, [rim, lip], [[(x, y) for x in lu] for y in rows_], group + 1, closed=True, normals=lip_n)
    mid = [inner(k, floor + (rim_z[k] - floor) * 0.45, ratio * 0.94) for k in range(len(cols))]
    low = [inner(k, floor, ratio * 0.86) for k in range(len(cols))]
    wall = [lip, mid, low] if lod == 0 and s.height < 2 else [lip, low]
    vs = (INNER[1] - 2, 26, 6) if len(wall) == 3 else (INNER[1] - 2, 6)
    _grid(mesh, wall, [[(x, INNER[0] + v) for x in us] for v in vs], group + 2, closed=True, normals=[
        [-(Vector((n[-1][k].x, n[-1][k].y, 0)).normalized() - UP * 0.35).normalized() for k in range(len(cols))]] * len(wall))
    c = sum(low[:-1], Vector()) / (len(cols) - 1)
    for k in range(len(cols) - 1):
        tri(mesh, [(p, (x / ATLAS, (INNER[0] + y) / ATLAS), UP) for p, x, y in
                   ((low[k], us[k], 14), (low[k + 1], us[k + 1], 14), (c, us[k], 5))], group + 3)
    return {"rim": rim}


def tube(mesh: de.Mesh, path: list[Vector], radii: list[float], sides: int, group: int, *, start: float, px: float = 300.0,
         cap: bool = True, snap: float = 0.6, seed: str = "") -> None:
    """A branch along `path`, its girth folded over BRANCH: the underside at the strip's foot, the top at its
    head, so moss and snow lie on the upper side. `start` is the strip's column (px) at the first point;
    `snap` is how far the broken end juts, in tip radii."""
    assert sides % 2 == 0 or sides == 3, sides
    rnd = random.Random(seed)
    n, rings, norms, uvs = len(path), [], [], []
    run = 0.0
    for i, p in enumerate(path):
        d = (path[min(i + 1, n - 1)] - path[max(i - 1, 0)]).normalized()
        e1 = UP.cross(d)
        e1 = e1.normalized() if e1.length > 0.12 else Vector((0.3, 0.9, 0)).cross(d).normalized()
        e2 = d.cross(e1)  # up, square to the branch
        run += (p - path[i - 1]).length if i else 0.0
        x = start + run * px
        lim = ATLAS - 6
        x = x if x <= lim else 2 * lim - x
        ring, nn, uv = [], [], []
        for s in range(sides + 1):
            a = 2 * math.pi * s / sides - math.pi / 2
            v = e1 * math.cos(a) + e2 * math.sin(a)
            ring.append(p + v * radii[i])
            nn.append(v.copy())
            t = s / sides
            uv.append((x, BRANCH[0] + 4 + (BRANCH[1] - 14) * (1 - abs(2 * t - 1))))
        rings.append(ring)
        norms.append(nn)
        uvs.append(uv)
    for r in rings:
        r[-1] = r[0]
    # Points run counter-clockwise seen from the tip, so the grid's outside is the tube's.
    _grid(mesh, rings, uvs, group, closed=True, normals=lifted(norms, LIFT))
    if cap:
        d = (path[-1] - path[-2]).normalized()
        tip = path[-1] + d * radii[-1] * snap + UP * radii[-1] * rnd.uniform(-0.4, 0.4)
        cx = END_X[0] + 30 + rnd.uniform(0, END_X[1] - 60)
        for s in range(sides):
            a, b = 2 * math.pi * s / sides, 2 * math.pi * (s + 1) / sides
            q = 14
            tri(mesh, [(p, (x / ATLAS, y / ATLAS), nn) for p, x, y, nn in (
                (rings[-1][s], cx + q * math.cos(a), MISC[0] + 40 + q * math.sin(a), (norms[-1][s] * 0.6 + d).normalized()),
                (rings[-1][s + 1], cx + q * math.cos(b), MISC[0] + 40 + q * math.sin(b), (norms[-1][s + 1] * 0.6 + d).normalized()),
                (tip, cx, MISC[0] + 40, d))], group)


def rounded(path: list[Vector], radii: list[float], n: int) -> tuple[list[Vector], list[float]]:
    """The path resampled to `n` points on a Catmull-Rom curve through its own, so a bend is not one hard kink."""
    ends = [path[0] * 2 - path[1], *path, path[-1] * 2 - path[-2]]
    out, r = [], []
    for k in range(n):
        x = k / (n - 1) * (len(path) - 1)
        i = min(int(x), len(path) - 2)
        t = x - i
        a, b, c, d = ends[i:i + 4]
        out.append((b * 2 + (c - a) * t + (a * 2 - b * 5 + c * 4 - d) * t * t + (b * 3 - a - c * 3 + d) * t ** 3) * 0.5)
        r.append(radii[i] + (radii[i + 1] - radii[i]) * t)
    return out, r


@dataclass
class Branch:
    """`pts` are (out along the azimuth, sideways, height), from inside the trunk; `keep` is the points LOD1
    and LOD2 keep (None: the LOD has no such branch). `start` is the BRANCH column, 0 where moss sits."""
    az: float
    pts: list[tuple[float, float, float]]
    r: tuple[float, float]  # at the trunk, at the tip
    start: float
    keep: tuple[tuple[int, ...] | None, tuple[int, ...] | None]


def branch(mesh: de.Mesh, s: Spec, b: Branch, lod: int, group: int, fat: float = 1.0) -> None:
    a = math.radians(b.az)
    d, t = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
    root = _axis(s, b.pts[0][2])
    path = [root + d * x + t * y + UP * z for x, y, z in b.pts]
    n = len(path)
    radii = [(b.r[0] + (b.r[1] - b.r[0]) * (i / (n - 1)) ** 0.8) * fat for i in range(n)]
    if b.keep[0] is not None and b.pts[0][0] < 0.35:  # it leaves the trunk: swell where it joins
        radii[0] *= 1.7
        radii[1] *= 1.25
    if lod:
        keep = b.keep[lod - 1]
        if keep is None:
            return
        path, radii = [path[i] for i in keep], [radii[i] for i in keep]
    elif n > 4:
        path, radii = rounded(path, radii, 2 * n - 2)
    tube(mesh, path, radii, (6, 4, 3)[lod], group, start=b.start, cap=lod < 2, seed=f"{s.seed}:{group}")


@dataclass
class Fungus:
    """A bracket fungus at `x` along a log, `around` its girth (degrees from level, + up), `r` m wide."""
    x: float
    around: float
    r: float


def log(piece: str, out: pathlib.Path, generator: str, *, half: float, radius: tuple[float, float], bury: float, bend: float,
        ends: tuple[list[tuple[float, float]], list[tuple[float, float]]], hollows: tuple[float, float], turn: float,
        stubs: list[tuple[float, float, float, float]], fungi: list[Fungus]) -> None:
    """A fallen log along x. `ends` are the broken outlines at -x and +x: how far each splinter juts past
    `half` at fractions round the girth, from the underside; `hollows` how deep each end is hollow; `turn` rolls
    the moss off the ridge (degrees); a stub is (x, degrees round from level, length, radius)."""
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_wood", materials.srgb("#8d8880"), 0.84)
    rnd = random.Random(piece)
    ph = [rnd.uniform(0, 6.28) for _ in range(8)]
    lift = radius[0] - bury

    def rad(x: float, a: float) -> float:
        t = (x + half) / (2 * half)
        r = radius[0] + (radius[1] - radius[0]) * t
        return r * (1 + 0.05 * math.sin(3 * a + ph[0] + 1.3 * x) + (0.03 + 0.05 * _smooth(abs(x), 0.5 * half, half)) * math.sin(6 * a + ph[1] - 0.5 * x) + 0.05 * math.sin(2.1 * x + ph[2]))

    def at(x: float, a: float, share: float = 1.0) -> Vector:
        r = rad(x, a) * share  # a: 0 at the underside, counter-clockwise seen from +x
        return Vector((x, bend * math.sin(1.1 * x + 0.5) + r * math.sin(a), radius[0] + (radius[1] - radius[0]) * (x + half) / (2 * half) - bury - r * math.cos(a)))

    def col(x: float) -> float:
        return 6 + (ATLAS - 12) * (x + half + 0.25) / (2 * half + 0.5)
    lods = []
    for lod, (sides, steps) in enumerate(((20, 10), (12, 5), (7, 1))):
        mesh = de.Mesh()
        ang = [math.radians(turn) + 2 * math.pi * k / sides for k in range(sides + 1)]

        def jut(e: int, k: int) -> float:
            f = (k % sides) / sides
            t = [*ends[e], (1.0, ends[e][0][1])]
            return _table(t, f) if lod < 2 else (max(v for _, v in t) * 0.6)
        pts, uvs = [], []
        for j in range(steps + 1):
            line, uv = [], []
            for k, a in enumerate(ang):
                x0, x1 = -half - jut(0, k), half + jut(1, k)
                x = x0 + (x1 - x0) * j / steps
                line.append(at(x, a))
                # Short of the strip's ends, so a far mip never mixes in the strips beside it.
                uv.append((col(x), LOG[0] + 4 + (LOG[1] - 10) * (1 - abs(2 * k / sides - 1))))
            pts.append(line)
            uvs.append(uv)
        n = lifted(grid_normals(pts, True), LIFT)
        _grid(mesh, pts, uvs, 1, closed=True, normals=n)
        for e, sign in ((0, -1), (1, 1)):
            rim = pts[0] if e == 0 else pts[-1]
            d = Vector((sign, 0, 0))
            us = [ATLAS * k / sides for k in range(sides + 1)]
            g = 2 + 4 * e
            if lod == 2:
                c = sum(rim[:-1], Vector()) / sides - d * 0.15
                for k in range(sides):
                    t = [(rim[k], (us[k] / ATLAS, (INNER[0] + 40) / ATLAS), d), (rim[k + 1], (us[k + 1] / ATLAS, (INNER[0] + 40) / ATLAS), d),
                         (c, (us[k] / ATLAS, (INNER[0] + 12) / ATLAS), d)]
                    tri(mesh, t if e else t[::-1], g)
                continue
            lip = [at(sign * (half + jut(e, k) - 0.05), a, 0.74) for k, a in enumerate(ang)]
            lu = [END_X[0] + 6 + (END_X[1] - 12) * abs((x / ATLAS * 2) % 2 - 1) for x in us]
            ln = [[(n[0 if e == 0 else -1][k] * 0.4 + d).normalized() for k in range(sides + 1)]] * 2
            _grid(mesh, [rim, lip], [[(x, y) for x in lu] for y in (MISC[0] + 8.0, MISC[0] + 44.0)], g, closed=True, flip=e == 0, normals=ln)
            floor = [at(sign * (half - hollows[e]), a, 0.62) for a in ang]
            wn = [[(d * 0.35 - Vector((0, math.sin(a), -math.cos(a)))).normalized() for a in ang]] * 2
            _grid(mesh, [lip, floor], [[(x, INNER[0] + v) for x in us] for v in (INNER[1] - 2, 8)], g + 1, closed=True, flip=e == 0, normals=wn)
            c = sum(floor[:-1], Vector()) / sides
            for k in range(sides):
                t = [(floor[k], (us[k] / ATLAS, (INNER[0] + 14) / ATLAS), d), (floor[k + 1], (us[k + 1] / ATLAS, (INNER[0] + 14) / ATLAS), d),
                     (c, (us[k] / ATLAS, (INNER[0] + 5) / ATLAS), d)]
                tri(mesh, t if e else t[::-1], g + 2)
        for i, (x, up, ln_, r) in enumerate(stubs if lod < 2 else ()):
            a = math.radians(up + 90)
            foot, tip = at(x, a, 0.6), at(x, a) + (at(x, a) - at(x, a, 0.0)).normalized() * ln_ + Vector((0.10, 0, 0))
            tube(mesh, [foot, foot.lerp(tip, 0.45), tip], [r * 1.9, r * 1.15, r], (6, 4)[lod], 20 + i, start=8, seed=f"{piece}{i}")
        for i, f in enumerate(fungi if lod < 2 else ()):
            a = math.radians(f.around + 90)
            c = at(f.x, a, 0.97)
            o = Vector((0, math.sin(a), 0)).normalized()  # level, out from the log
            s = Vector((1, 0, 0))
            k_ = 7 if lod == 0 else 4
            top, under = [], []
            for k in range(k_ + 1):
                b = math.pi * k / k_
                p = c + s * (math.cos(b) * f.r) + o * (math.sin(b) * f.r * 0.85 - 0.03)
                top.append((p + UP * 0.012, (FUNGUS_X[0] + 6 + (FUNGUS_X[1] - 12) * k / k_, MISC[0] + 62.0)))
                under.append((p - UP * 0.018, (FUNGUS_X[0] + 6 + (FUNGUS_X[1] - 12) * k / k_, MISC[0] + 80.0)))
            mid = c + UP * 0.035 - o * 0.03
            low = c - UP * 0.085 - o * 0.03
            ccw = s.cross(o).z > 0
            for k in range(k_):
                (p, u), (q, v) = top[k], top[k + 1]
                (p2, u2), (q2, v2) = under[k], under[k + 1]
                rim_n = [((x_ - c).normalized() + UP * 0.3).normalized() for x_ in (p, q)]
                def uv(t: tuple) -> tuple:
                    return t[0] / ATLAS, t[1] / ATLAS
                m = (u[0] + v[0]) / 2
                fs = [[(mid, uv((m, MISC[0] + 8.0)), UP), (p, uv(u), UP), (q, uv(v), UP)],
                      [(p2, uv(u2), rim_n[0]), (q2, uv(v2), rim_n[1]), (q, uv((v[0], MISC[0] + 74.0)), rim_n[1])],
                      [(p2, uv(u2), rim_n[0]), (q, uv((v[0], MISC[0] + 74.0)), rim_n[1]), (p, uv((u[0], MISC[0] + 74.0)), rim_n[0])],
                      [(low, uv((m, MISC[0] + 20.0)), -UP), (q2, uv((v2[0], MISC[0] + 56.0)), -UP), (p2, uv((u2[0], MISC[0] + 56.0)), -UP)]]
                for t in fs:
                    tri(mesh, t if ccw else t[::-1], 40 + i)
        lods.append(mesh.object(f"{piece}_lod{lod}", [mat]))
    b = half + 0.08
    col_ = _box(f"{piece}_hull", b, radius[0] * 0.92, -0.1, lift + radius[0] * 0.95)
    finish(piece, out, generator, lods, col_, {"buryM": bury})


def _box(name: str, x: float, y: float, z0: float, z1: float):
    """A log's collider: a box with its long edges cut."""
    bm = bmesh.new()
    for sx in (-x, x):
        for yy, zz in ((-y, z0), (y, z0), (y, z0 + 0.6 * (z1 - z0)), (0.55 * y, z1), (-0.55 * y, z1), (-y, z0 + 0.6 * (z1 - z0))):
            bm.verts.new((sx, yy, zz))
    bmesh.ops.convex_hull(bm, input=bm.verts)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    return scene.link(bpy.data.objects.new(name, me))


@dataclass
class Root:
    """One bare root: (out, sideways, height) points along `az`, radii at its two ends."""
    az: float
    pts: list[tuple[float, float, float]]
    r: tuple[float, float]
    keep: tuple[tuple[int, ...] | None, tuple[int, ...] | None]


def tangle(piece: str, out: pathlib.Path, generator: str, roots: list[Root], collider: tuple[float, float], fat=(1.0, 1.12, 1.35)) -> None:
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_wood", materials.srgb("#8d8880"), 0.84)
    lods = []
    for lod in range(3):
        mesh = de.Mesh()
        for i, b in enumerate(roots):
            a = math.radians(b.az)
            d, t = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
            path = [d * x + t * y + UP * z for x, y, z in b.pts]
            n = len(path)
            radii = [(b.r[0] + (b.r[1] - b.r[0]) * k / (n - 1)) * fat[lod] for k in range(n)]
            if lod:
                if b.keep[lod - 1] is None:
                    continue
                path, radii = [path[k] for k in b.keep[lod - 1]], [radii[k] for k in b.keep[lod - 1]]
            else:
                path, radii = rounded(path, radii, 2 * n)
            tube(mesh, path, radii, (6, 4, 3)[lod], i + 1, start=250 + 83 * i % 400, cap=lod < 2 and b.pts[-1][2] > 0, seed=f"{piece}{i}")
        lods.append(mesh.object(f"{piece}_lod{lod}", [mat]))
    finish(piece, out, generator, lods, de.prism(f"{piece}_hull", collider[0], -0.05, collider[1], 10), {"roots": len(roots)})


def finish(piece: str, out: pathlib.Path, generator: str, lods: list, col, stats: dict) -> None:
    maps, st = atlas()
    de.finish(piece, out, generator, lods, col, maps, SIZES, {}, {**st, **stats})


def tree(piece: str, out: pathlib.Path, generator: str, s: Spec, branches: list[Branch], collider: tuple[float, float], fat=(1.0, 1.25, 1.4)) -> None:
    """`collider` is a prism's (reach, height) round the trunk: a walker passes under the branches."""
    scene.reset_scene(piece)
    s.seed = piece
    mat = materials.pbr_material(f"{piece}_wood", materials.srgb("#8d8880"), 0.84)
    lods = []
    for lod in range(3):
        mesh = de.Mesh()
        trunk(mesh, s, lod)
        for i, b in enumerate(branches):
            branch(mesh, s, b, lod, 10 + i, fat[lod])
        lods.append(mesh.object(f"{piece}_lod{lod}", [mat]))
    col = de.prism(f"{piece}_hull", collider[0], -0.1, collider[1], 10)
    finish(piece, out, generator, lods, col, {"buryM": s.bury, "branches": len(branches)})
