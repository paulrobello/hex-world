"""The desert cacti (refs: assets-source/refs/desert ref-3): saguaro, column, barrel and prickly pear.

One 1024 px atlas for the four, drawn in numpy (`atlas`), owned by cactus_saguaro and borrowed by the
others. Its regions, in px:
- RIBS: four ribs side by side over the full height, valley to valley, 16 areoles up each. V is
  periodic, so a stem longer than the strip restarts it at a row of vertices (unique maps clamp).
  The normal map carries the rib's round section over the geometry's radial normals, so every LOD
  shades as ribs;
- FINS: the spines of the same four ribs in profile, alpha-tested, for the thin cards that stand out
  along each crest. They are what the silhouette shows close up; their coverage is far under half, so
  the mips drop them with distance instead of shimmering;
- PADS: two prickly-pear faces; CROWN: the barrel's woolly top; FLOWER: a yellow flower from above.

Slots: `<piece>_skin` (opaque) and `<piece>_spines` (alpha-tested, roughness 0.8). Bases run below
the ground so a stem stands in a dune slope without a gap."""
from __future__ import annotations

import math
import pathlib
import random
from dataclasses import dataclass

import numpy as np
from mathutils import Matrix, Vector

import _desert as de
from lib import materials, scene

ATLAS = 1024
SIZES = {"albedo": 1024, "normal": 512, "orm": 512, "masks": 256}
RIB_PX, RIB_TILES, AREOLES = 96, 4, 16
FIN_X, FIN_PX = 400, 48
PAD_X, PAD_PX = (608, 816), (192, 256)
CROWN, FLOWER, DISC_PX = (608, 288), (816, 288), 192
RIB_W, RIB_DEPTH = 0.18, 0.05  # metres across and into the rib the normal map is drawn for
LOD2_WHY = ("the spines and flowers are at most 0.1 m, a third of a pixel at 400 m (0.31 m a pixel, "
            "45 degree vertical field of view, 1080 rows)")


# --- Atlas ---

def _areole_y(k: int, i: int) -> float:
    step = ATLAS / AREOLES
    jitter = 5.0 * math.sin(7.3 * k + 2.9 * i)
    return (i + 0.25 + 0.5 * (k % 2)) * step + jitter


def _paint(m: de.Maps, win, cov, colour, rough: float | None = None) -> None:
    ys, xs = win
    m.albedo[ys, xs, :3] = de.mix(m.albedo[ys, xs, :3], colour, cov)
    if rough is not None:
        m.rough[ys, xs] += (rough - m.rough[ys, xs]) * cov


def _spines(m: de.Maps, x: float, y: float, rng, lengths: tuple, angles: list[float], r: float,
            shape: tuple, wrap: bool, alpha: bool = False) -> None:
    root, tip = de.srgb("#b98f58"), de.srgb("#f1e4c2")
    for a in angles:
        ln = rng.uniform(*lengths)
        q = (x + ln * math.cos(a), y + ln * math.sin(a))
        if not alpha:  # a thin shade under each spine lifts it off the skin
            s = de.stroke(shape, (x + 1, y - 1.5), (q[0] + 1, q[1] - 1.5), r + 0.5, r * 0.6, wrap)
            if s:
                _paint(m, s[0], s[1] * 0.35, de.srgb("#263d1c"))
        s = de.stroke(shape, (x, y), q, r, r * 0.45, wrap)
        if s:
            win, cov, t = s
            _paint(m, win, cov, de.mix(root, tip, np.clip(t * 1.6, 0, 1)), 0.8)
            if alpha:
                m.albedo[win[0], win[1], 3] = np.maximum(m.albedo[win[0], win[1], 3], cov)


def _areole(m: de.Maps, x: float, y: float, r: float, shape: tuple, wrap: bool) -> None:
    s = de.stroke(shape, (x, y - r), (x, y + r), r * 2.1, r * 2.1, wrap)
    if s:
        _paint(m, s[0], s[1] * 0.35, de.srgb("#2f4a22"))
    s = de.stroke(shape, (x, y - r * 0.4), (x, y + r * 0.4), r, r, wrap)
    if s:
        _paint(m, s[0], s[1], de.srgb("#d9c69d"), 0.9)


def _skin(h: int, w: int, rng, wrap_y: bool) -> tuple[np.ndarray, np.ndarray]:
    """(colour factor field, fine relief in metres): blotches, vertical streaks and fine grain."""
    mott = de.noise(h, w, 90, 30, rng)
    streak = de.noise(h, w, 60, 3, rng)
    grain = de.noise(h, w, 2.0, 2.0, rng)
    return 1.0 + 0.055 * mott + 0.035 * streak + 0.02 * grain, 0.00022 * grain + 0.0006 * streak


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#5c7a45", 0.74)
    m.wet[:] = 0.35
    nrng, rng = np.random.default_rng(31), random.Random("cactus atlas")
    full = (ATLAS, ATLAS)

    # Ribs.
    w = RIB_PX * RIB_TILES
    f = ((np.arange(w) + 0.5) / RIB_PX) % 1.0
    round_ = np.sin(math.pi * f) ** 0.8
    factor, relief = _skin(ATLAS, w, nrng, True)
    col = de.mix(de.srgb("#4c5f35"), de.srgb("#7e9355"), de.smooth(round_, 0.0, 0.62))
    col = de.mix(col, de.srgb("#a5b077"), de.smooth(round_, 0.72, 1.0) * 0.75)
    m.albedo[:, :w, :3] = col[None] * factor[..., None]
    m.ao[:, :w] = (0.58 + 0.42 * de.smooth(round_, 0.05, 0.7))[None]
    m.rough[:, :w] = (0.76 - 0.06 * round_)[None]
    slope = np.clip(np.gradient(RIB_DEPTH * round_) * RIB_PX / RIB_W, -1.5, 1.5)
    for k in range(RIB_TILES):  # one-sided at the valleys, where the section has a crease
        slope[k * RIB_PX], slope[(k + 1) * RIB_PX - 1] = 1.5, -1.5
    fine = de.normal_of(relief, RIB_PX / RIB_W, wrap_y=True) * 2 - 1
    n = np.stack([fine[..., 0] / fine[..., 2] - slope[None], fine[..., 1] / fine[..., 2], np.ones_like(factor)], -1)
    m.normal[:, :w] = n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5
    for x in range(w, w + 8):  # the last valley, carried into the gutter
        for a in (m.albedo, m.normal, m.ao, m.rough):
            a[:, x] = a[:, w - 1]
    for k in range(RIB_TILES):
        for i in range(AREOLES):
            x, y = (k + 0.5) * RIB_PX + rng.uniform(-2, 2), _areole_y(k, i)
            _areole(m, x, y, 4.2, full, True)
            star = [math.radians(d + rng.uniform(-12, 12)) for d in (20, 75, 125, 170, 215, 270, 325)]
            _spines(m, x, y, rng, (13, 24), star, 1.5, full, True)

    # Fins: spines in profile, the crest at the region's left edge.
    fx = slice(FIN_X, FIN_X + FIN_PX * RIB_TILES)
    m.albedo[:, fx, :3] = de.srgb("#dcc798")
    m.albedo[:, fx, 3] = 0.0
    m.rough[:, fx], m.snow[:, fx] = 0.8, 0.25
    for k in range(RIB_TILES):
        x0 = FIN_X + k * FIN_PX
        for i in range(AREOLES):
            fan = [math.radians(d + rng.uniform(-8, 8)) for d in (-58, -30, -4, 26, 55)]
            _spines(m, x0 + 1.0, _areole_y(k, i), rng, (25, 42), fan, 1.9, full, True, alpha=True)
            win, cov, _ = de.stroke(full, (x0 + 1, _areole_y(k, i) - 3), (x0 + 1, _areole_y(k, i) + 3), 4, 4, True)
            keep = win[1] >= x0
            m.albedo[win[0], win[1], 3] = np.maximum(m.albedo[win[0], win[1], 3], cov * keep)
    fin_cov = de.coverage(m.albedo[:, fx, 3])

    # Prickly-pear pads: a staggered grid of areoles on a smooth face, paler toward the rim.
    pw, ph = PAD_PX
    for t, x0 in enumerate(PAD_X):
        ys, xs = np.mgrid[0:ph, 0:pw]
        a, b = (xs + 0.5) / pw * 2 - 1, (ys + 0.5) / ph * 2 - 1
        rad = np.hypot(a, b)
        factor = 1 + 0.045 * de.noise(ph, pw, 40, 40, nrng) + 0.02 * de.noise(ph, pw, 2, 2, nrng)
        c = de.mix(de.srgb("#798d59"), de.srgb("#98a96f"), de.smooth(rad, 0.45, 1.0))
        c = de.mix(c, de.srgb("#a3ab72"), de.smooth(rad, 0.9, 1.02) * 0.6)
        sl = (slice(0, ph), slice(x0, x0 + pw))
        m.albedo[(*sl, slice(0, 3))] = c * factor[..., None]
        m.rough[sl] = 0.74
        m.ao[sl] = 1.0
        height = 0.0006 * de.noise(ph, pw, 9, 9, nrng)
        dots = []
        for j in range(10):
            for i in range(7):
                px_ = (i + 0.25 + 0.5 * (j % 2)) / 7 * pw + rng.uniform(-3, 3)
                py_ = (j + 0.5) / 10 * ph + rng.uniform(-3, 3)
                if math.hypot(px_ / pw * 2 - 1, py_ / ph * 2 - 1) < 0.94:
                    dots.append((px_, py_))
                    height += 0.0016 * np.exp(-((xs - px_) ** 2 + (ys - py_) ** 2) / 42.0)
        m.normal[sl] = de.normal_of(height, 640.0)
        for px_, py_ in dots:
            _areole(m, x0 + px_, py_, 2.6, full, False)
            star = [rng.uniform(0, 2 * math.pi) for _ in range(2)]
            _spines(m, x0 + px_, py_, rng, (4, 7), star, 0.8, full, False)

    # The barrel's woolly crown.
    x0, y0 = CROWN
    ys, xs = np.mgrid[0:DISC_PX, 0:DISC_PX]
    a, b = (xs + 0.5) / DISC_PX * 2 - 1, (ys + 0.5) / DISC_PX * 2 - 1
    rad = np.hypot(a, b)
    tuft = de.noise(DISC_PX, DISC_PX, 5, 5, nrng)
    c = de.mix(de.srgb("#c9b986"), de.srgb("#7f8f57"), np.clip(de.smooth(rad, 0.35, 1.0) + 0.25 * tuft, 0, 1))
    sl = (slice(y0, y0 + DISC_PX), slice(x0, x0 + DISC_PX))
    m.albedo[(*sl, slice(0, 3))] = c * (1 + 0.08 * tuft)[..., None]
    m.normal[sl] = de.normal_of(0.0018 * tuft, 500.0)
    m.rough[sl], m.ao[sl] = 0.92, np.clip(0.85 + 0.12 * tuft, 0.5, 1)
    for _ in range(70):
        r, th = 86 * math.sqrt(rng.random()), rng.uniform(0, 2 * math.pi)
        _spines(m, x0 + 96 + r * math.cos(th), y0 + 96 + r * math.sin(th), rng, (7, 13), [th + rng.uniform(-1, 1)],
                1.1, full, False)

    # A flower from above: two rings of pointed petals round an orange eye.
    x0, y0 = FLOWER
    sl = (slice(y0, y0 + DISC_PX), slice(x0, x0 + DISC_PX))
    th = np.arctan2(b, a)
    m.albedo[(*sl, slice(0, 3))] = de.srgb("#e8a81c")
    m.albedo[(*sl, 3)] = 0.0
    m.rough[sl], m.snow[sl] = 0.8, 0.5
    height = np.zeros_like(rad)
    for ring, (count, reach, light) in enumerate(((13, 0.95, 0.88), (11, 0.7, 1.05))):
        s = ((th / (2 * math.pi) * count + 0.5 * ring) % 1.0) - 0.5
        half = 0.5 * np.sqrt(np.clip(1 - (rad / reach) ** 3, 0, 1)) * (0.75 + 0.25 * np.clip(rad / reach, 0, 1))
        on = (np.abs(s) < half) & (rad < reach)
        c = de.mix(de.srgb("#e58f12"), de.srgb("#ffd23c"), de.smooth(rad, 0.15 * reach, 0.8 * reach))
        c = c * (light * (1 - 0.3 * de.smooth(np.abs(s) / np.maximum(half, 1e-3), 0.5, 1.0)))[..., None]
        m.albedo[(*sl, slice(0, 3))][on] = c[on]
        m.albedo[(*sl, 3)][on] = 1.0
        height[on] = 0.004 * (1 + ring) - 0.012 * np.abs(s[on])
    eye = rad < 0.2
    m.albedo[(*sl, slice(0, 3))][eye] = de.srgb("#b8650f")
    height[eye] = 0.012
    m.normal[sl] = de.normal_of(height, 900.0)
    m.albedo[(*sl, slice(0, 3))] = de.bleed(m.albedo[(*sl, slice(0, 3))], m.albedo[(*sl, 3)], 12)
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"finCoverageByMip": fin_cov, "flowerCoverageByMip": de.coverage(m.albedo[(*sl, 3)])}


# --- Ribbed stems ---

@dataclass
class Row:
    """One ring of a stem: centre, axis, radius at the crests, the outward normal's tilt toward the
    axis (radians) and the arc length up the skin from the foot."""
    c: Vector
    t: Vector
    r: float
    tilt: float
    s: float


def stem_rows(path: list[Vector], radii: list[float], dome: int, height: float = 1.0) -> list[Row]:
    """Rows along `path`, then a dome of `dome` rows ending at a pole; `height` stretches the dome."""
    rows, s = [], 0.0
    for i, p in enumerate(path):
        a, b = path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)]
        if i:
            s += (p - path[i - 1]).length
        rows.append(Row(p, (b - a).normalized(), radii[i], 0.0, s))
    top = rows[-1]
    for k in range(1, dome + 1):
        phi = 0.5 * math.pi * k / dome
        rows.append(Row(top.c + top.t * (top.r * height * math.sin(phi)), top.t, top.r * math.cos(phi), phi,
                        top.s + top.r * phi * (1 + height) / 2))
    return rows


def _wrapped(rows: list[Row], v_per_m: float) -> list[Row]:
    """Adds a row wherever the strip's V passes a whole number (the atlas clamps, so V restarts there)."""
    out = [rows[0]]
    for a, b in zip(rows, rows[1:]):
        for n in range(math.floor(a.s * v_per_m) + 1, math.ceil(b.s * v_per_m)):
            f = (n / v_per_m - a.s) / (b.s - a.s)
            if 0.02 < f < 0.98:
                out.append(Row(a.c.lerp(b.c, f), a.t.lerp(b.t, f).normalized(), a.r + (b.r - a.r) * f,
                               a.tilt + (b.tilt - a.tilt) * f, n / v_per_m))
            else:  # snap the nearer row onto the wrap
                (a if f <= 0.02 else b).s = n / v_per_m
        out.append(b)
    return out


def stem(mesh: de.Mesh, rows: list[Row], ribs: int, cols: int, v_per_m: float, group: int, depth: float = 0.2,
         fins: tuple[int, float, float, float] | None = None, spin: float = 0.0) -> None:
    """A ribbed skin over `rows`. cols 3: a valley and two shoulders per rib; 2: valley and crest; 0: one
    flat side per two ribs. fins = (every nth rib, first s, last s, width m): the spine cards."""
    rows = _wrapped(rows, v_per_m)
    if cols:
        prof = {3: [(0.0, 1 - depth), (0.29, 0.985), (0.71, 0.985)], 2: [(0.0, 1 - depth), (0.5, 1.0)]}[cols]
        columns = [(i, f, k) for i in range(ribs) for f, k in prof]
    else:
        columns = [(i, 0.0, 1 - 0.4 * depth) for i in range(0, ribs, 2)]
    e1 = rows[0].t.orthogonal().normalized()
    rings, axes = [], []
    prev = rows[0].t
    for row in rows:
        e1 = (prev.rotation_difference(row.t) @ e1).normalized()  # parallel transport: the ribs never twist
        prev = row.t
        e2 = row.t.cross(e1)
        axes.append((e1.copy(), e2))
        ring = []
        for i, f, k in columns:
            th = spin + 2 * math.pi * (i + f) / ribs
            d = e1 * math.cos(th) + e2 * math.sin(th)
            ring.append((row.c + d * row.r * k, d * math.cos(row.tilt) + row.t * math.sin(row.tilt)))
        rings.append(ring)
    n = len(columns)
    for a, b, ra, rb in zip(rows, rows[1:], rings, rings[1:]):
        base = math.floor((a.s + b.s) / 2 * v_per_m)
        va, vb = a.s * v_per_m - base, b.s * v_per_m - base
        for j in range(n):
            jn = (j + 1) % n
            i, f, _ = columns[j]
            width = (columns[jn][0] - i) % ribs if not cols else 0
            f1 = f + width if width else (columns[jn][1] or 1.0)
            u0, u1 = ((i % RIB_TILES + q) * RIB_PX / ATLAS for q in (f, f1))
            quad = [(ra[j][0], (u0, va), ra[j][1]), (ra[jn][0], (u1, va), ra[jn][1]),
                    (rb[jn][0], (u1, vb), rb[jn][1]), (rb[j][0], (u0, vb), rb[j][1])]
            if b.r < 1e-4:
                quad = [quad[0], quad[1], (rb[j][0], ((u0 + u1) / 2, vb), rb[j][1])]
            mesh.face(quad, 0, group)
    if not fins:
        return
    every, s0, s1, fw = fins
    for i in range(0, ribs, every):
        th = spin + 2 * math.pi * (i + 0.5) / ribs
        k = i % RIB_TILES
        u0, u1 = (FIN_X + k * FIN_PX) / ATLAS, (FIN_X + (k + 1) * FIN_PX - 1) / ATLAS
        for (a, xa), (b, xb) in zip(zip(rows, axes), list(zip(rows, axes))[1:]):
            if a.s < s0 - 1e-6 or b.s > s1 + 1e-6:
                continue
            base = math.floor((a.s + b.s) / 2 * v_per_m)
            quad = []
            for row, (x1, x2), out_ in ((a, xa, 0.0), (a, xa, fw), (b, xb, fw), (b, xb, 0.0)):
                d = x1 * math.cos(th) + x2 * math.sin(th)
                nrm = d * math.cos(row.tilt) + row.t * math.sin(row.tilt)
                side = row.t.cross(d)
                quad.append((row.c + d * row.r * 0.975 + nrm * out_, (u1 if out_ else u0, row.s * v_per_m - base),
                             (nrm + side * 0.6 + Vector((0, 0, 0.2))).normalized()))
            mesh.face(quad, 1, 1000 + group * 40 + i)


def arm_path(z: float, reach: float, top: float, az: float, n: int, start: float) -> list[Vector]:
    """An arm: out of the trunk at height z, sagging a little, then bending up to `top`."""
    d = Vector((math.cos(az), math.sin(az), 0.0))
    p = [d * start + Vector((0, 0, z)), d * reach * 0.86 + Vector((0, 0, z + 0.02)),
         d * reach + Vector((0, 0, z + 0.34)), d * (reach + 0.05) + Vector((0, 0, top))]
    assert p[3].z - p[2].z > 0.36 + 0.1, f"arm at z {z} is too short for its elbow: raise its top"
    out = []
    for i in range(n + 1):  # a cubic Bezier over the elbow, then the straight upper arm
        t = i / n
        out.append(p[0] * (1 - t) ** 3 + p[1] * 3 * t * (1 - t) ** 2 + p[2] * 3 * t * t * (1 - t)
                   + (p[2] + Vector((0, 0, 0.36))) * t ** 3)
    out.append(p[3])
    return out


# --- Pads ---

def pad(mesh: de.Mesh, foot: Vector, up: Vector, face: Vector, length: float, width: float, thick: float,
        sides: int, tile: int, group: int) -> None:
    """One flat oval pad from its foot along `up`, facing +-face: an egg outline, narrower at the foot."""
    up = up.normalized()
    face = (face - up * face.dot(up)).normalized()
    side = up.cross(face)
    mid = foot + up * length / 2
    x0, (pw, ph) = PAD_X[tile], PAD_PX

    def at(psi: float, q: float) -> tuple[float, float]:
        y = -math.cos(psi) * q
        egg = 0.86 + 0.17 * y - 0.05 * y * y
        return math.sin(psi) * q * egg, y

    def uv(a: float, b: float, sgn: float) -> tuple[float, float]:
        return ((x0 + pw * (0.5 + 0.49 * a * sgn)) / ATLAS, ph * (0.5 + 0.49 * b) / ATLAS)

    for sgn in (1.0, -1.0):
        rim, lip = [], []
        for k in range(sides):
            psi = 2 * math.pi * (k + 0.5) / sides
            (a, b), (c, d) = at(psi, 1.0), at(psi, 0.84)
            out = (side * a * length + up * b * width).normalized()  # the ellipse's own normal
            rim.append((mid + side * a * width / 2 + up * b * length / 2, uv(a, b, sgn), out))
            lip.append((mid + side * c * width / 2 + up * d * length / 2 + face * sgn * thick * 0.42,
                        uv(c, d, sgn), (face * sgn + out * 0.55).normalized()))
        centre = (mid + face * sgn * thick / 2, uv(0.0, 0.0, sgn), face * sgn)
        for k in range(sides):
            kn = (k + 1) % sides
            tri = [centre, lip[k], lip[kn]]
            quad = [lip[k], rim[k], rim[kn], lip[kn]]
            if sgn < 0:
                tri, quad = tri[::-1], quad[::-1]
            mesh.face(tri, 0, group)
            mesh.face(quad, 0, group)


# --- Pieces ---

def _materials(piece: str, spines: bool) -> list:
    out = [materials.pbr_material(f"{piece}_skin", materials.srgb("#5c7a45"), 0.74)]
    if spines:
        out.append(materials.pbr_material(f"{piece}_spines", materials.srgb("#dcc798"), 0.8))
    return out


def _finish(piece: str, out: pathlib.Path, generator: str, lods: list, col, spines: bool, stats: dict) -> None:
    maps, cov = atlas()
    drops = {f"{piece}_spines": LOD2_WHY} if spines else {}
    de.finish(piece, out, generator, lods, col, maps, SIZES, drops, {**cov, **stats})


@dataclass
class Arm:
    z: float
    reach: float
    top: float
    az: float  # degrees
    r: float


def _trunk(height: float, r: float, foot: float, neck: float, bury: float, lean: float, rows: int, dome: int,
           dome_h: float) -> list[Row]:
    """A trunk: `foot` and `neck` are the radii at the ground and under the dome as shares of r."""
    top = height - r * neck * dome_h
    path, radii = [], []
    for i in range(rows + 1):
        t = i / rows
        z = -bury + (top + bury) * t
        h = max(z, 0.0) / top
        path.append(Vector((lean * math.sin(h * 2.6), lean * 0.6 * math.sin(h * 4.1), z)))
        swell = foot + (1 - foot) * math.sin(min(h / 0.55, 1.0) * math.pi / 2)
        radii.append(r * (swell if h < 0.55 else 1 - (1 - neck) * ((h - 0.55) / 0.45) ** 1.5))
    return stem_rows(path, radii, dome, dome_h)


def build_columnar(piece: str, out: pathlib.Path, generator: str, *, height: float, r: float, ribs: int,
                   arms: tuple[Arm, ...] = (), lean: float = 0.03, v_per_m: float, bury: float = 0.25,
                   trunk_rows: int = 4, fin: float = 0.07) -> None:
    """A saguaro or a single column: trunk plus arms, three LODs, a round collider at the trunk."""
    scene.reset_scene(piece)
    mats = _materials(piece, True)
    lods = []
    for lod, (cols, rows, dome, elbow, every) in enumerate(
            ((3, trunk_rows, 3, 6, 1), (2, 2, 2, 3, 4), (0, 1, 1, 1, 0))):
        mesh = de.Mesh()
        t = _trunk(height, r, 0.78, 0.86, bury, lean, rows, dome, 1.15)
        top = t[-1].s if lod == 0 else t[len(t) - dome - 1].s
        # Fins stop one row short of the pole, where the crests meet.
        last = t[-2].s if lod == 0 else top
        stem(mesh, t, ribs, cols, v_per_m, 0, fins=(every, bury * 0.6, last, fin) if every else None)
        for k, a in enumerate(arms):
            az = math.radians(a.az)
            path = arm_path(a.z, a.reach, a.top - a.r * 1.1, az, elbow, r * 0.45)
            radii = [a.r * (0.8 + 0.2 * min(1.0, i / 2)) for i in range(len(path))]
            radii[-1] = a.r * 0.94
            rows_ = stem_rows(path, radii, min(dome, 2), 1.1)
            lo = next(q.s for q in rows_ if q.c.xy.length > r + 0.02)
            hi = rows_[-2].s if lod == 0 else rows_[len(path) - 1].s
            stem(mesh, rows_, 8, min(cols, 2), v_per_m, k + 1, fins=(every, lo, hi, fin * 0.9) if every else None)
        lods.append(mesh.object(f"{piece}_lod{lod}", mats if lod < 2 else mats[:1]))
    col = de.prism(f"{piece}_collider", r, -bury, height, 12)
    _finish(piece, out, generator, lods, col, True, {"buryM": bury, "ribs": ribs})


def build_barrel(piece: str, out: pathlib.Path, generator: str, *, height: float, r: float, ribs: int,
                 v_per_m: float, bury: float, flowers: int, flower: float) -> None:
    scene.reset_scene(piece)
    mats = _materials(piece, True)
    crown_r = r * 0.40
    lods = []
    for lod, (cols, rows, every) in enumerate(((3, 7, 1), (2, 5, 4), (0, 3, 0))):
        mesh = de.Mesh()
        # The profile: a squashed ball from below the ground to the crown's rim, at even angles.
        lo, hi = -1.02, math.acos(crown_r / r)
        mid = height * 0.45
        above, below = (height - mid) / math.sin(hi), (mid + bury) / math.sin(-lo)
        prof = []
        for i in range(rows + 1):
            a = lo + (hi - lo) * i / rows
            prof.append((r * math.cos(a) ** 0.92, mid + math.sin(a) * (above if a >= 0 else below), a))
        s, line = 0.0, []
        for i, (rr, zz, a) in enumerate(prof):
            if i:
                s += math.hypot(rr - prof[i - 1][0], zz - prof[i - 1][1])
            line.append(Row(Vector((0, 0, zz)), Vector((0, 0, 1)), rr, a, s))
        stem(mesh, line, ribs, cols, v_per_m, 0, depth=0.17,
             fins=(every, line[1].s, line[-1].s, 0.06) if every else None)
        # The crown: a woolly disc dished between the flowers, its edge on the skin's last row.
        n = ribs if cols else ribs // 2
        rim = [(crown_r * math.cos(2 * math.pi * k / n), crown_r * math.sin(2 * math.pi * k / n)) for k in range(n)]

        def crown_uv(x: float, y: float) -> tuple[float, float]:
            q = 0.47 * DISC_PX / crown_r
            return ((CROWN[0] + DISC_PX / 2 + x * q) / ATLAS, (CROWN[1] + DISC_PX / 2 + y * q) / ATLAS)

        c = Vector((0, 0, height - 0.045))
        for k in range(n):
            tri = [(c, crown_uv(0, 0), Vector((0, 0, 1)))]
            for x, y in (rim[k], rim[(k + 1) % n]):
                p = Vector((x, y, height))
                tri.append((p, crown_uv(x, y), Vector((-x, -y, crown_r * 2.2))))
            mesh.face(tri, 0, 900)
        # Flowers: shallow four-sided cups leaning out round the crown.
        rng = random.Random(piece)
        for k in range(flowers if lod < 2 else 0):
            th = 2 * math.pi * (k + rng.uniform(-0.16, 0.16)) / flowers
            d = Vector((math.cos(th), math.sin(th), 0))
            nrm = (d * rng.uniform(0.35, 0.75) + Vector((0, 0, 1))).normalized()
            size = flower * rng.uniform(0.88, 1.14)
            c0 = d * crown_r * rng.uniform(0.93, 1.06) + Vector((0, 0, height + 0.004))
            e1 = nrm.orthogonal().normalized()
            e1 = Matrix.Rotation(rng.uniform(0, 6.28), 3, nrm) @ e1
            e2 = nrm.cross(e1)
            pts = []
            for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                p = c0 + (e1 * sx + e2 * sy) * size / 2 + nrm * size * 0.2
                uv = ((FLOWER[0] + DISC_PX * (0.5 + 0.49 * sx)) / ATLAS, (FLOWER[1] + DISC_PX * (0.5 + 0.49 * sy)) / ATLAS)
                pts.append((p, uv, (nrm + (e1 * sx + e2 * sy) * -0.25).normalized()))
            mid = (c0, ((FLOWER[0] + DISC_PX / 2) / ATLAS, (FLOWER[1] + DISC_PX / 2) / ATLAS), nrm)
            if lod == 0:
                for q in range(4):
                    mesh.face([mid, pts[q], pts[(q + 1) % 4]], 1, 2000 + k)
            else:
                mesh.face([(p - nrm * size * 0.15, u, nn) for p, u, nn in pts], 1, 2000 + k)
        lods.append(mesh.object(f"{piece}_lod{lod}", mats if lod < 2 else mats[:1]))
    col = de.prism(f"{piece}_collider", r * 0.98, -bury, height, 12)
    _finish(piece, out, generator, lods, col, True, {"buryM": bury, "ribs": ribs, "flowers": flowers})


@dataclass
class Pad:
    """A pad: its parent's index (None: rooted), where on the parent's rim it grows (degrees from the
    parent's tip), its lean from vertical in the plant's plane and out of it (degrees), the yaw of
    its face, its length and its width (m)."""
    parent: int | None
    at: float
    lean: float
    out: float
    yaw: float
    length: float
    width: float


def build_prickly(piece: str, out: pathlib.Path, generator: str, *, pads: list[Pad], roots: list[tuple],
                  thick: float, collider_r: float, collider_h: float) -> None:
    scene.reset_scene(piece)
    mats = _materials(piece, False)
    placed = []
    root = iter(roots)
    for p in pads:
        a, b = math.radians(p.lean), math.radians(p.out)
        up = Vector((math.sin(a), math.sin(b), math.cos(a) * math.cos(b))).normalized()
        yw = math.radians(p.yaw)
        face = Vector((math.sin(yw), -math.cos(yw), 0.0))
        if p.parent is None:
            foot = Vector(next(root))
        else:
            pf, pu, pn, pl, pw = placed[p.parent]
            ps = pu.cross((pn - pu * pn.dot(pu)).normalized())
            psi = math.radians(p.at)
            y = math.cos(psi)
            egg = 0.86 + 0.17 * y - 0.05 * y * y
            # Sunk into the parent's rim, so no pad hangs on a point.
            foot = pf + pu * pl / 2 * (1 + 0.93 * y) + ps * math.sin(psi) * egg * 0.93 * pw / 2 - up * 0.022
        placed.append((foot, up, face, p.length, p.width))
    lods = []
    for lod, sides in enumerate((20, 9, 0)):
        mesh = de.Mesh()
        for k, (foot, up, face, ln, w) in enumerate(placed):
            if sides:
                pad(mesh, foot, up, face, ln, w, thick, sides, k % 2, k)
                continue
            # LOD2: a flat lozenge on each side.
            side = up.cross((face - up * face.dot(up)).normalized())
            n = side.cross(up)
            x0 = PAD_X[k % 2]
            for sgn in (1.0, -1.0):
                q = [(foot + up * ln * f + side * w * 0.5 * g + n * sgn * 0.004,
                      ((x0 + PAD_PX[0] * (0.5 + 0.45 * g * sgn)) / ATLAS, PAD_PX[1] * (0.05 + 0.9 * f) / ATLAS), n * sgn)
                     for f, g in ((0.0, 0.0), (0.55, 0.95), (1.0, 0.0), (0.55, -0.95))]
                mesh.face(q if sgn > 0 else q[::-1], 0, k)
        lods.append(mesh.object(f"{piece}_lod{lod}", mats))
    col = de.prism(f"{piece}_collider", collider_r, -0.1, collider_h, 10)
    _finish(piece, out, generator, lods, col, False, {"pads": len(pads)})
