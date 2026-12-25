"""The tundra's frost-split granite and its moss cushion (refs: assets-source/refs/tundra ref-3): the
large boulder in three blocks, the small one in two, the scree heap, and the low cushion that borrows
the same atlas. Scripted, no Cycles bake.

A stone is a convex solid cut from planes. Every face keeps its plane, so the split faces stay crisp;
an edge is a narrow pale chamfer whose width varies along it (`_skin`), as fresh frost-broken granite
wears. A crack's walls run from granite into the dark through a gradient strip, since a shared atlas
carries no occlusion of its own.

One 1024 px atlas at 262 px/m, drawn in numpy (`atlas`) and owned by boulder_frost_large: a wall region
(V up the face from the soiled foot, lichen above it), the chamfer strips, the crack strip, the
crack's dark inside, and the moss with its rosette lichen, unrolled by arc length."""
from __future__ import annotations

import math
import pathlib
import random
from dataclasses import dataclass, field

import bpy
import numpy as np
from mathutils import Matrix, Vector, geometry

import _desert as de
from lib import collider, materials, scene

ATLAS, PX = 1024, 262.0
SIZES = {"albedo": 1024, "normal": 512, "orm": 512, "masks": 256}
GAP = 8
FOOT = 48  # px rows of the wall region below the ground line
WALL_H = 616
MOSS = 376  # px square, at the atlas's top left
MOSS_Y = ATLAS - MOSS - GAP
STRIP_X = MOSS + 3 * GAP
STRIP_W = ATLAS - STRIP_X - GAP
EDGES = [(MOSS_Y + k * 40, 24) for k in range(2)]  # (first row, rows) of the chamfer strips
CRACK = (MOSS_Y + 2 * 40, 60)
DARK = (MOSS_Y + 2 * 40 + 60 + 2 * GAP, 24)
CLEAN = (DARK[0] + DARK[1] + 2 * GAP, 170)  # granite with no lichen: the freshly broken scree
UP = Vector((0, 0, 1))
SPLIT = -0.12  # walls are cut here (m): what lies deeper squeezes into the foot rows and costs no density above


# --- The atlas ---

def _blob(h: int, w: int, cy: float, cx: float, r: float, rng: np.random.Generator) -> np.ndarray:
    """A lobed crustose patch: 1 inside, soft for a texel at its rim, periodic in x."""
    ys, xs = np.mgrid[0:h, 0:w]
    dx = (xs - cx + w / 2) % w - w / 2
    dy = ys - cy
    th = np.arctan2(dy, dx)
    edge = r * (1 + sum(rng.uniform(0.05, 0.2) / k ** 0.4 * np.sin(k * th + rng.uniform(0, 6.28)) for k in (2, 3, 5, 9, 14)))
    return np.clip(edge - np.hypot(dx, dy) + 0.5, 0, 1).astype(np.float32)


def _granite(h: int, w: int, rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """(colour, height m, grain) of the weathered grey granite."""
    dark, body, pale = (de.srgb(c) for c in ("#51504f", "#7b7a78", "#a3a19d"))
    tall = max(2 * h, 512)  # a short strip still gets round grain
    n = [de.noise(tall, w, s, s, rng)[:h] for s in (70, 22, 7, 2.7)]
    tone = np.clip(0.5 + 0.09 * n[0] + 0.11 * n[1] + 0.11 * n[2] + 0.07 * n[3], 0, 1)
    c = de.mix(de.mix(dark, body, np.clip(tone * 2, 0, 1)), pale, np.clip(tone * 2 - 1, 0, 1))
    fleck = de.smooth(de.noise(tall, w, 3.4, 3.4, rng)[:h], 1.4, 2.6)
    c = de.mix(c, dark * 0.8, fleck * 0.3)
    pit = de.smooth(n[1], 0.9, 2.0)
    return c, 0.0045 * n[0] + 0.0016 * n[1] - 0.0022 * pit + 0.0005 * n[2] + 0.0001 * n[3], n[3]


def _lichen(c: np.ndarray, height: np.ndarray, rough: np.ndarray, spots: list, rng: np.random.Generator) -> np.ndarray:
    """Pale yellow-grey crusts: each spot a cluster of lobed patches with a paler rim and a grainy middle."""
    h, w = c.shape[:2]
    lo, hi = de.srgb("#a7a88a"), de.srgb("#d8d8bc")
    grain = de.noise(2 * h, w, 3.2, 3.2, rng)[:h]
    for cy, cx, r in spots:
        cover = np.zeros((h, w), np.float32)
        for k in range(rng.integers(5, 9)):
            a, d = rng.uniform(0, 6.28), 0 if k == 0 else r * rng.uniform(0.6, 1.9)
            cover = np.maximum(cover, _blob(h, w, cy + d * math.sin(a), cx + d * math.cos(a), r * (1 if k == 0 else rng.uniform(0.18, 0.6)), rng))
        cover *= de.smooth(grain, -2.1, -0.9)
        c = de.mix(c, de.mix(lo, hi, np.clip(0.55 + 0.3 * grain, 0, 1)), cover * 0.92)
        height += 0.0022 * cover + 0.0007 * cover * grain
        rough += 0.05 * cover
    return c


def _put(m: de.Maps, y: int, x: int, c, height, rough, ao, pad: int = GAP, wrap: bool = False) -> None:
    """Writes a block at (row y, column x) and repeats its rim into the gutter round it."""
    h, w = c.shape[:2]
    n = de.normal_of(height, PX, wrap_x=wrap)
    rows = np.clip(np.arange(-pad, h + pad), 0, h - 1)
    cols = np.arange(w) if wrap else np.clip(np.arange(-pad, w + pad), 0, w - 1)
    x0 = x if wrap else x - pad
    at = (slice(y - pad, y + h + pad), slice(x0, x0 + len(cols)))
    ix = np.ix_(rows, cols)
    m.albedo[(*at, slice(0, 3))], m.normal[at] = c[ix], n[ix]
    m.rough[at], m.ao[at] = np.broadcast_to(rough, (h, w))[ix], np.broadcast_to(ao, (h, w))[ix]


def _moss(rng: np.random.Generator) -> tuple:
    s = MOSS
    lo, mid, hi = (de.srgb(c) for c in ("#40421b", "#686626", "#8b863c"))
    n = [de.noise(2 * s, 2 * s, k, k, rng)[:s, :s] for k in (60, 18, 5, 2.6)]
    ys, xs = (np.mgrid[0:s, 0:s] + 0.5) / s * 2 - 1
    out = np.hypot(xs, ys)  # 1 at the foot of the cushion
    tone = np.clip(0.52 + 0.10 * n[0] + 0.08 * n[1] + 0.09 * n[2] + 0.11 * n[3] - 0.38 * de.smooth(out + 0.05 * n[1], 0.62, 0.98), 0, 1)
    c = de.mix(de.mix(lo, mid, np.clip(tone * 2, 0, 1)), hi, np.clip(tone * 2 - 1, 0, 1))
    height = 0.004 * n[1] + 0.0016 * n[2] + 0.0009 * n[3]
    ao = np.clip(1 - 0.55 * de.smooth(out, 0.7, 1.0) + 0.05 * n[2], 0.3, 1)
    pale, shade = de.srgb("#919c84"), de.srgb("#56624a")
    # Rosettes of leafy lichen: radial lobes that fork toward the rim, paler at their tips.
    for cy, cx, r in ((0.10, 0.34, 40), (0.27, 0.50, 13), (-0.04, 0.53, 9),
                      (0.42, -0.36, 25), (0.55, -0.22, 17), (0.36, -0.16, 10),
                      (-0.50, 0.08, 15), (-0.58, 0.20, 8), (-0.16, -0.64, 21), (-0.33, -0.58, 10), (0.70, 0.22, 17)):
        dx, dy = (xs - cx) * s / 2, (ys - cy) * s / 2
        d, th = np.hypot(dx, dy) / r, np.arctan2(dy, dx)
        k = int(rng.integers(13, 18))
        lobe = np.cos(k * th + rng.uniform(0, 6.28) + 1.6 * np.sin(2 * th + rng.uniform(0, 6.28)))
        fork = np.cos(2.3 * k * th + rng.uniform(0, 6.28))
        rim = 0.80 + 0.13 * np.sin(2 * th + rng.uniform(0, 6.28)) + 0.055 * lobe + 0.05 * fork + 0.05 * n[2]
        cover = np.clip((rim - d) * r * 0.8 + 0.5, 0, 1)
        vein = np.clip(0.5 + 0.30 * lobe * d + 0.28 * fork * d + 0.22 * np.sin(d * r * 1.1 + 2 * lobe) + 0.12 * n[3], 0, 1)
        c = de.mix(c, de.mix(shade, pale, np.clip(vein * 0.7 + 0.45 * d, 0, 1)), cover)
        height = height + cover * (0.006 + 0.004 * vein)
        ring = np.clip(1 - np.abs(rim + 0.1 - d) * r * 0.25, 0, 1) * (1 - cover)
        c = c * (1 - 0.35 * ring)[..., None]
    return c, height, 0.9, ao


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#8b8a88", 0.82)
    m.wet[:] = 0.55
    rng, w = np.random.default_rng(311), ATLAS
    soil, deep = de.srgb("#574f47"), de.srgb("#2b2a2a")
    # Walls.
    c, hgt, g = _granite(WALL_H, w, rng)
    rough = 0.82 + 0.02 * g
    spots = [(240, 90, 27), (455, 210, 34), (330, 345, 17), (540, 430, 30), (285, 560, 30), (420, 640, 21), (520, 760, 26),
             (225, 800, 16), (390, 905, 32), (575, 60, 20), (560, 900, 18), (345, 730, 11), (470, 540, 12), (250, 420, 10)]
    c = _lichen(c, hgt, rough, spots, rng)
    v = (np.arange(WALL_H)[:, None] - FOOT) / PX + 0.05 * de.noise(64, w, 1, 60, rng)[0][None] + 0.03 * de.noise(2 * WALL_H, w, 14, 20, rng)[:WALL_H]
    foot = np.clip(1 - de.smooth(v, -0.04, 0.26), 0, 1)
    c = de.mix(c, soil, foot * 0.5)
    ao = 1 - 0.45 * np.clip(1 - de.smooth(v, -0.02, 0.2), 0, 1)
    _put(m, GAP, 0, c, hgt, np.clip(rough, 0, 0.94), ao, wrap=True)
    luma = float(c.mean())
    # Chamfers: granite at both sides, paler and smoother along the middle where the edge wears.
    for y, h in EDGES:
        c, hgt, g = _granite(h, STRIP_W, rng)
        t = np.abs((np.arange(h)[:, None] + 0.5) / h * 2 - 1)
        worn = np.clip(1.05 - t + 0.16 * de.noise(64, STRIP_W, 1, 18, rng)[0][None] + 0.05 * g, 0, 1)
        _put(m, y, STRIP_X, de.mix(c, de.srgb("#c0beb9"), worn * 0.34), hgt * 0.4, 0.78, 1.0)
    # A crack's wall: granite at its lip, dark inside.
    y, h = CRACK
    c, hgt, g = _granite(h, STRIP_W, rng)
    t = (np.arange(h)[:, None] + 0.5) / h + 0.05 * de.noise(64, STRIP_W, 1, 24, rng)[0][None]
    dk = de.smooth(t, 0.05, 0.95)
    _put(m, y, STRIP_X, de.mix(c, deep, dk * 0.85), hgt, 0.88, 1 - 0.75 * dk)
    y, h = DARK
    c, hgt, g = _granite(h, STRIP_W, rng)
    _put(m, y, STRIP_X, de.mix(c, deep * 0.55, np.full((h, STRIP_W), 0.95)), hgt, 0.92, 0.25)
    y, h = CLEAN
    c, hgt, g = _granite(h, STRIP_W, rng)
    _put(m, y, STRIP_X, c, hgt, 0.82 + 0.02 * g, 1.0)
    c, hgt, rough, ao = _moss(rng)
    _put(m, MOSS_Y, GAP, c, hgt, rough, ao, pad=GAP - 1)
    m.snow[MOSS_Y - GAP:, :STRIP_X - GAP] = 0.75
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"albedoLuma": round(luma, 3)}


# --- Convex solids ---

@dataclass
class Plane:
    n: Vector
    d: float
    tag: str = "wall"  # wall, crack (dark inside) or hidden (never drawn)


def plane(az: float, el: float, at: tuple[float, float, float], tag: str = "wall") -> Plane:
    """The plane through `at` whose outward normal points to azimuth `az` (0 = +x, 90 = +y) at
    elevation `el`, degrees."""
    a, e = math.radians(az), math.radians(el)
    n = Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e)))
    return Plane(n, n.dot(Vector(at)), tag)


@dataclass
class Solid:
    """One convex block: its faces as (corner ring counter-clockwise from outside, normal, tag)."""
    faces: list[tuple[list[Vector], Vector, str]] = field(default_factory=list)


def solid(planes: list[Plane], floor: float, big: float = 6.0) -> Solid:
    """The intersection of the half spaces above z = `floor`, whose bottom is never drawn."""
    p = [Vector((x, y, z)) for z in (floor, big) for x, y in ((-big, -big), (big, -big), (big, big), (-big, big))]
    faces = [([p[i] for i in ids], Vector(n), "hidden") for ids, n in (
        ((3, 2, 1, 0), (0, 0, -1)), ((4, 5, 6, 7), (0, 0, 1)), ((0, 1, 5, 4), (0, -1, 0)), ((1, 2, 6, 5), (1, 0, 0)),
        ((2, 3, 7, 6), (0, 1, 0)), ((3, 0, 4, 7), (-1, 0, 0)))]
    for pl in planes:
        kept, cap = [], []
        for ring, n, tag in faces:
            out = []
            for a, b in zip(ring, ring[1:] + ring[:1]):
                da, db = pl.n.dot(a) - pl.d, pl.n.dot(b) - pl.d
                if da <= 1e-7:
                    out.append(a)
                if (da < -1e-7 and db > 1e-7) or (da > 1e-7 and db < -1e-7):
                    lo, hi, dl, dh = (a, b, da, db) if da < db else (b, a, db, da)  # one order for both faces
                    q = lo.lerp(hi, dl / (dl - dh))
                    out.append(q)
                    cap.append(q)
            if len(out) > 2:
                kept.append((out, n, tag))
        if cap:
            c = sum(cap, Vector()) / len(cap)
            e1 = pl.n.orthogonal().normalized()
            e2 = pl.n.cross(e1)
            cap.sort(key=lambda q: math.atan2((q - c).dot(e2), (q - c).dot(e1)))
            ring = [q for i, q in enumerate(cap) if (q - cap[i - 1]).length > 1e-5]
            if len(ring) > 2:
                kept.append((ring, pl.n, pl.tag))
        faces = kept
    return Solid(faces)


def moved(s: Solid, mat: Matrix) -> Solid:
    r = mat.to_3x3()
    return Solid([([mat @ p for p in ring], (r @ n).normalized(), tag) for ring, n, tag in s.faces])


# --- The skin ---

def _frame(n: Vector) -> tuple[Vector, Vector]:
    """(u, v) axes in a face: v up its slope (toward +y on a level top)."""
    v = UP - n * n.z if n.z < 0.97 else Vector((0, 1, 0)) - n * n.y
    v.normalize()
    return v.cross(n), v


def _sliver(a: Vector, b: Vector, c: Vector) -> bool:
    """Under 0.2 mm high: too thin for a tangent, and too thin to see."""
    long = max((b - a).length, (c - b).length, (a - c).length)
    return (b - a).cross(c - a).length < 2e-4 * long


class Skin:
    """Collects a stone's faces with their atlas UVs."""

    def __init__(self, seed: str) -> None:
        self.mesh, self.seed, self.count = de.Mesh(), seed, 0

    def _rng(self, key: str) -> random.Random:
        return random.Random(f"{self.seed}:{key}")

    def wall_uv(self, ring: list[Vector], n: Vector, key: str):
        """The face's place in the wall region: V from the ground line on a wall, above the soiled foot on a top."""
        u, v = _frame(n)
        rng = self._rng(key)
        us, vs = [p.dot(u) for p in ring], [p.dot(v) for p in ring]
        wide = max(us) - min(us)
        if n.z < 0.7:
            base = min((p.dot(v) for p in ring if abs(p.z) < 1e-6), default=None)
            base = base if base is not None else ring[0].dot(v) - ring[0].z / max(v.z, 0.2)
            cut = SPLIT / max(v.z, 0.2)
            hi, deep = max(vs) - base, max(base + cut - min(vs), 1e-3)
            s = min(PX, (WALL_H - FOOT - 2) / max(hi, 1e-3), (ATLAS - 4) / wide)
            y0 = GAP + FOOT
            squeeze = min(s, (FOOT - 2 + cut * s) / deep)
            x0 = 2 + rng.uniform(0, ATLAS - 4 - wide * s)

            def place(p: Vector) -> tuple[float, float]:
                h = p.dot(v) - base
                y = h * s if h >= cut else cut * s + (h - cut) * squeeze
                return (x0 + (p.dot(u) - min(us)) * s) / ATLAS, (y0 + y) / ATLAS
            return place
        else:
            base, tall = min(vs), max(vs) - min(vs)
            free = WALL_H - FOOT - 90
            s = min(PX, free / tall, (ATLAS - 4) / wide)
            y0 = GAP + FOOT + 88 + rng.uniform(0, free - tall * s)
        x0 = 2 + rng.uniform(0, ATLAS - 4 - wide * s)
        return lambda p: ((x0 + (p.dot(u) - min(us)) * s) / ATLAS, (y0 + (p.dot(v) - base) * s) / ATLAS)

    def wall(self, ring: list[Vector], n: Vector, key: str) -> None:
        """A face in the wall region, cut at SPLIT where it runs on below it."""
        uv = self.wall_uv(ring, n, key)
        if n.z >= 0.7 or min(p.z for p in ring) >= SPLIT - 1e-4 or max(p.z for p in ring) <= SPLIT + 1e-4:
            self.flat(ring, n, uv)
            return
        for sign in (1, -1):
            part = []
            for a, b in zip(ring, ring[1:] + ring[:1]):
                da, db = (a.z - SPLIT) * sign, (b.z - SPLIT) * sign
                if da >= 0:
                    part.append(a)
                if da * db < 0:
                    part.append(a.lerp(b, da / (da - db)))
            self.flat([p for i, p in enumerate(part) if (p - part[i - 1]).length > 1e-5], n, uv)

    def flat(self, ring: list[Vector], n: Vector, uv) -> None:
        for tri in geometry.tessellate_polygon([ring]):
            a, b, c = (ring[i] for i in tri)
            area = (b - a).cross(c - a)
            if _sliver(a, b, c):
                continue
            t = (a, b, c) if area.dot(n) > 0 else (a, c, b)
            self.mesh.face([(p, uv(p), n) for p in t], 0, self.count)

    def patch(self, ring: list[Vector], n: Vector, key: str, block: tuple[int, int], scale: float = PX) -> None:
        """A small face laid flat inside one of the strip blocks."""
        u, v = _frame(n)
        us, vs = [p.dot(u) for p in ring], [p.dot(v) for p in ring]
        s = min(scale, (block[1] - 2) / max(max(vs) - min(vs), 1e-4), (STRIP_W - 4) / max(max(us) - min(us), 1e-4))
        x0 = STRIP_X + 2 + self._rng(key).uniform(0, STRIP_W - 4 - (max(us) - min(us)) * s)
        y0 = block[0] + block[1] / 2 - (max(vs) - min(vs)) * s / 2
        self.flat(ring, n, lambda p: ((x0 + (p.dot(u) - min(us)) * s) / ATLAS, (y0 + (p.dot(v) - min(vs)) * s) / ATLAS))

    def ribbon(self, a: list[Vector], b: list[Vector], key: str, block: tuple[int, int], n: Vector | None = None) -> None:
        """Quads between two rails, U along them, V from rail a to rail b across the block."""
        run = [0.0]
        for p, q in zip(a, a[1:]):
            run.append(run[-1] + (q - p).length)
        s = min(PX, (STRIP_W - 4) / max(run[-1], 1e-4))
        x0 = STRIP_X + 2 + self._rng(key).uniform(0, STRIP_W - 4 - run[-1] * s)
        va, vb = (block[0] + 0.5) / ATLAS, (block[0] + block[1] - 0.5) / ATLAS
        for i in range(len(a) - 1):
            for t in (((a, i, va), (a, i + 1, va), (b, i + 1, vb)), ((a, i, va), (b, i + 1, vb), (b, i, vb))):
                p = [r[k] for r, k, _ in t]
                area = (p[1] - p[0]).cross(p[2] - p[0])
                if _sliver(*p):
                    continue
                nn = n or area.normalized()
                self.mesh.face([(r[k], ((x0 + run[k] * s) / ATLAS, v), nn) for r, k, v in t], 0, self.count)

    def add(self, s: Solid, key: str, worn: float, chips: bool, dark: float = 0.10, clean: bool = False) -> None:
        """One block. `worn` is its mean chamfer width (m), 0 for bare faces; `chips` varies the
        widths along the long edges; `dark` is how far a crack's wall runs before it is black."""
        faces = [f for f in s.faces if f[2] != "hidden"]

        def vid(p: Vector) -> tuple:
            return (round(p.x, 4), round(p.y, 4), round(p.z, 4))

        shared: dict = {}
        for fi, (ring, _, _) in enumerate(faces):
            for a, b in zip(ring, ring[1:] + ring[:1]):
                shared.setdefault(frozenset((vid(a), vid(b))), []).append(fi)
        widths: dict = {}  # edge: [(t from its lower id, width)]
        if worn:
            for e in sorted(shared, key=sorted):
                rng = self._rng(f"{key}:{sorted(e)}")
                ends = [Vector(p) for p in sorted(e)]
                ln = (ends[1] - ends[0]).length
                if len(shared[e]) < 2:
                    widths[e] = [(0.0, 0.0), (1.0, 0.0)]
                    continue
                crack = any(faces[f][2] == "crack" for f in shared[e])
                w = worn * rng.uniform(0.7, 1.25) * (0.55 if crack else 1.0)
                k = min(4, int(ln / (8 * worn))) if chips else 0
                mids = [((i + 1 + rng.uniform(-0.3, 0.3)) / (k + 1), w * rng.choice((0.45, 0.7, 1.0, 1.9))) for i in range(k)]
                widths[e] = [(0.0, w), *mids, (1.0, w)]
        scale = 1.0
        while worn:  # the insets of a small face must not cross: narrow the whole block's chamfers until none do
            insets = [self._inset(ring, n, widths, scale, vid) for ring, n, _ in faces]
            if all(insets):
                break
            scale *= 0.8
            short = [(round((b - a).length, 4), vid(a), vid(b)) for r, _, _ in faces for a, b in zip(r, r[1:] + r[:1])]
            assert scale > 0.05, (self.seed, key, "its shortest edges", sorted(short)[:3])
        corners: dict = {}
        rails: dict = {}
        for fi, (ring, n, tag) in enumerate(faces):
            if not worn:
                if tag == "crack" or clean:
                    self.patch(ring, n, f"{key}:{fi}", CLEAN if clean else DARK)
                else:
                    self.wall(ring, n, f"{key}:{fi}")
                self.count += 1
                continue
            sides = insets[fi]
            core = [p for side in sides for p in side[:-1]]
            core = [p for i, p in enumerate(core) if (p - core[i - 1]).length > 1e-5]
            for j, side in enumerate(sides):
                a, b = ring[j], ring[(j + 1) % len(ring)]
                e = frozenset((vid(a), vid(b)))
                rails.setdefault(e, []).append((side if vid(a) == min(e) else side[::-1], n))
                corners.setdefault(vid(a), []).append((side[0], n))
            if tag == "crack":
                c = sum(core, Vector()) / len(core)
                reach = min((p - c).length for p in core)
                deep = [p + (c - p) * min(dark / max((p - c).length, 1e-4), 0.8 * dark / max(dark, reach) + 0.2 * (dark < reach)) for p in core]
                for j in range(len(core)):
                    jn = (j + 1) % len(core)
                    self.ribbon([core[j], core[jn]], [deep[j], deep[jn]], f"{key}:{fi}:{j}", CRACK, n)
                self.patch(deep, n, f"{key}:{fi}", DARK)
            elif clean:
                self.patch(core, n, f"{key}:{fi}", CLEAN)
            else:
                self.wall(core, n, f"{key}:{fi}")
            self.count += 1
        for i, (e, pair) in enumerate(sorted(rails.items(), key=lambda x: sorted(x[0]))):
            if len(pair) < 2 or widths[e][0][1] == 0:
                continue
            (a, na), (b, nb) = pair
            nn = (na + nb).normalized()
            if (a[-1] - a[0]).cross(b[0] - a[0]).dot(nn) < 0:
                a, b = b, a
            self.ribbon(a, b, f"{key}:e{i}", EDGES[i % len(EDGES)], nn)
            self.count += 1
        for k, (v, cs) in enumerate(sorted(corners.items())):
            nn = sum((n for _, n in cs), Vector()).normalized()
            e1 = nn.orthogonal().normalized()
            e2 = nn.cross(e1)
            c = sum((p for p, _ in cs), Vector()) / len(cs)
            ring = [p for p, _ in sorted(cs, key=lambda x: math.atan2((x[0] - c).dot(e2), (x[0] - c).dot(e1)))]
            ring = [p for i, p in enumerate(ring) if (p - ring[i - 1]).length > 1e-5]
            if len(ring) > 2:
                self.patch(ring, nn, f"{key}:c{k}", EDGES[k % len(EDGES)])
                self.count += 1

    @staticmethod
    def _inset(ring, n, widths, scale, vid):
        """Per side of the face, its inset points from corner to corner, or None if the inset folds."""
        m = len(ring)
        w, inward = [], []
        for j in range(m):
            a, b = ring[j], ring[(j + 1) % m]
            row = widths[frozenset((vid(a), vid(b)))]
            row = row if vid(a) < vid(b) else [(1 - t, x) for t, x in reversed(row)]
            w.append([(t, x * scale) for t, x in row])
            inward.append(n.cross((b - a).normalized()))
        pts = []
        for j in range(m):  # corner j: where the lines of sides j - 1 and j, moved in, meet
            i1, i2 = inward[j - 1], inward[j]
            w1, w2 = w[j - 1][-1][1], w[j][0][1]
            c = i1.dot(i2)
            den = 1 - c * c
            if den < 1e-4:
                pts.append(ring[j] + i2 * w2)
                continue
            pts.append(ring[j] + i1 * ((w1 - c * w2) / den) + i2 * ((w2 - c * w1) / den))
        out = []
        for j in range(m):
            a, b = ring[j], ring[(j + 1) % m]
            d = (b - a).normalized()
            side = [pts[j]] + [a.lerp(b, t) + inward[j] * x for t, x in w[j][1:-1]] + [pts[(j + 1) % m]]
            if any((q - p).dot(d) < 0.004 for p, q in zip(side, side[1:])):
                return None
            out.append(side)
        return out

    def object(self, name: str, mat) -> bpy.types.Object:
        return self.mesh.object(name, [mat])


# --- Pieces ---

def fill(x: float, half: float, y: float, top: float) -> list[Plane]:
    """A dark block in the crack at x, `half` m thick each way, y m deep each way and `top` m tall."""
    return [plane(0, 0, (x + half, 0, 0), "crack"), plane(180, 0, (x - half, 0, 0), "crack"), plane(90, 12, (0, y, 0), "crack"),
            plane(-90, 12, (0, -y, 0), "crack"), plane(0, 90, (0, 0, top), "crack")]


def cut(x: float, az: float, el: float, foot: float, top: float, tall: float, y: float = 0.0) -> tuple[Plane, Plane]:
    """A crack through (x, y): the planes that bound the block before it and the block after it,
    `foot` m apart at the ground and `top` m apart at height `tall`."""
    open_ = math.degrees(math.atan2((top - foot) / 2, tall))
    a = math.radians(az)
    h = Vector((math.cos(a), math.sin(a), 0)) * foot / 2
    p = Vector((x, y, 0))
    before = plane(az, el + open_, tuple(p - h), "crack")
    after = plane(az + 180, open_ - el, tuple(p + h), "crack")
    return before, after


def boulder(piece: str, out: pathlib.Path, generator: str, *, blocks: list[tuple[list[Plane], Matrix]],
            fills: list[list[Plane]], bury: float, worn: float, dark: float) -> None:
    """A frost-split boulder: each block a convex solid, nudged apart by its own matrix. `fills` stand
    dark inside the cracks, set back from the faces, so no daylight shows through one."""
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_rock", materials.srgb("#8b8a88"), 0.82)
    solids = [moved(solid(pl, -bury), mx) for pl, mx in blocks]
    lods = []
    for i, (w, chips) in enumerate(((worn, True), (worn * 1.2, False), (0.0, False))):
        skin = Skin(piece)
        for k, s in enumerate(solids):
            skin.add(s, f"b{k}", w, chips, dark)
        for k, pl in enumerate(fills if i < 2 else ()):
            skin.add(solid(pl, -bury), f"f{k}", 0.0, False)
        lods.append(skin.object(f"{piece}_lod{i}", mat))
    finish(piece, out, generator, lods, bury)


def finish(piece: str, out: pathlib.Path, generator: str, lods: list, bury: float, **stats) -> None:
    # The hull of LOD1 less the points where `Skin.wall` cuts its faces: they lie on edges and leave slivers.
    pts = bpy.data.meshes.new(f"{piece}_points")
    pts.from_pydata([v.co for v in lods[1].data.vertices if abs(v.co.z - SPLIT) > 1e-3], [], [])
    src = scene.link(bpy.data.objects.new(f"{piece}_points", pts))
    col = collider.collider_from(src, "hull", f"{piece}_collider")
    bpy.data.objects.remove(src, do_unlink=True)
    maps, st = atlas()
    de.finish(piece, out, generator, lods, col, maps, SIZES, {},
              {**st, **stats, "buryM": bury})
