"""The swamp's weeping willows (refs: assets-source/refs/swamp_willow): the old broad tree_willow and the smaller
lopsided tree_willow_b. Scripted, no Cycles bake; both share one 1024 px atlas drawn in numpy, owned by tree_willow.

A trunk is one skin from its fork to its root tips; limbs are tubes that leave it, arch and fall. The leaves are
hanging cards ("curtains"): each leaves a limb, arches over and falls straight, and maps a strip of hanging twigs whose
body repeats down the card (BODY) and ends in ragged tips (TIP), so a curtain of any length keeps its leaves' size.

Two slots: `bark` is opaque and `leaves` alpha-tested, because the season tint reaches every alpha-tested slot and
would redden the wood. The pieces are props, not trees, for the wind: a tree leans from its base, so its top swings
more than the tips of its curtains, while a plant bends by U squared, which is 0 on the trunk, small on the limbs and
1 at a curtain's tips (TEXCOORD_1 `wind`; V is a phase per limb with a little of its own per card).

A curtain's twigs gather in locks about 0.35 m wide. The gaps inside a lock carry an alpha just under the cutoff, so
they are open near the camera and close in the far mips, where a leaf is thinner than a texel; the gaps between locks
carry none and stay open."""
from __future__ import annotations

import math
import pathlib
import random
from dataclasses import dataclass, field

import numpy as np
from mathutils import Vector

import _deadwood as dw
import _desert as de
from lib import materials, scene

ATLAS = 1024
SIZES = {"albedo": 1024, "normal": 512, "orm": 512, "masks": 256}
FOOT = (0, 250)  # (first row, rows): the trunk's lowest metre with moss between its roots; wraps in x
MOSSY = (250, 120)  # bark with moss along the middle of its girth (a limb's upper side); wraps in x
CLEAN = (370, 164)  # bare bark, one drawing with the two below; wraps in x
BAND = (MOSSY[0] + 3, CLEAN[0] + CLEAN[1] - 4)  # the rows a length of limb runs over, up and back down by turns
BARE = 0.17  # and the share of the strip's width whose rows there are bare
TIP = (560, 256)  # curtains: the ragged ends, from their tips up
BODY = (816, 184)  # and the stretch above, which repeats; rows above it repeat its foot
TILE, TILES = 256, 4
PX = 256.0  # texels per metre of a curtain
TIP_M, BODY_M = TIP[1] / PX, BODY[1] / PX
VEIL = 0.42  # alpha of the gaps inside a lock
VEIL_PX = 16  # and how far round a twig they reach
ROOTS = 5
LONG = 3.6  # a curtain this long (m) swings the slot's whole wind amplitude, a shorter one less
UP = Vector((0, 0, 1))


# --- The atlas ---

def _bark(h: int, w: int, rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """(colour, height in metres, ao) of old willow bark: grey-brown ridges that part and meet again round long
    furrows, grain along y. Wraps in x."""
    pale, body, low, deep = (de.srgb(c) for c in ("#a0968a", "#7d7166", "#594d43", "#2a221b"))
    t = 2 * h

    def n(ly: float, lx: float) -> np.ndarray:
        return de.noise(t, w, ly, lx, rng)[:h]
    # Plates side by side: a coordinate across the grain, pushed about by slow noise, cut into cells whose borders are
    # the furrows. Two sizes, so a wide plate splits into narrow ones along part of its length.
    x = np.arange(w)[None] / w
    push = 0.55 * n(210, 90) + 0.20 * n(70, 34)

    def furrows(cells: int, k: float, wide: float) -> np.ndarray:
        d = np.abs((x * cells + k * push + 0.5) % 1 - 0.5) * 2  # 0 on a furrow, 1 on a plate's middle
        return d / wide
    a = furrows(21, 1.0, 0.42 + 0.10 * np.clip(n(120, 40), -1.5, 1.5))
    b = furrows(61, 1.9, 0.30)
    there = de.smooth(n(100, 26), -0.5, 0.7)
    wide = np.clip(1 - a, 0, 1) ** 0.8 * de.smooth(n(130, 22), -1.5, -0.3)
    fine = np.clip(1 - b, 0, 1) * there * 0.62
    furrow = np.clip(np.maximum(wide, fine), 0, 1)
    cross = np.exp(-((n(8, 17) / 0.17) ** 2)) * 0.75 * (1 - furrow)  # short breaks across the plates
    flake = n(10, 4)
    tone = np.clip(0.55 + 0.12 * n(170, 60) + 0.10 * n(60, 9) + 0.13 * flake - 0.50 * cross, 0, 1)
    c = de.mix(de.mix(low, body, np.clip(tone * 2, 0, 1)), pale, np.clip(tone * 2 - 1, 0, 1))
    c = de.mix(c, deep, 0.85 * furrow)
    ridge = 0.022 * (1 - furrow)
    return c, ridge - 0.004 * cross + 0.0012 * flake, 1 - 0.50 * furrow - 0.10 * cross


def _moss_on(c, hgt, ao, cover, rng):
    """`dw._grow` with the willow's brighter moss (ref-3)."""
    c, hgt, ao, m = dw._grow(c, hgt, ao, cover, rng)
    return np.clip(c * (1 + m[..., None] * (np.array([1.22, 1.20, 0.92]) - 1)), 0, 1), hgt, ao, m


class _Leaves:
    """Paints narrow leaves back to front on a strip that wraps on y when asked."""

    def __init__(self, h: int, w: int, wrap: bool) -> None:
        self.h, self.w, self.wrap = h, w, wrap
        self.rgb = np.zeros((h, w, 3), np.float32)
        self.alpha = np.zeros((h, w), np.float32)
        self.ao = np.full((h, w), 0.6, np.float32)
        self.nrm = np.zeros((h, w, 3), np.float32)
        self.nrm[..., 2] = 1.0

    def _window(self, x0: float, x1: float, y0: float, y1: float):
        xs = np.arange(max(0, int(x0)), min(self.w, int(x1) + 1))
        ys = np.arange(int(math.floor(y0)), int(y1) + 1)
        if not self.wrap:
            ys = ys[(ys >= 0) & (ys < self.h)]
        return (None, None) if len(xs) == 0 or len(ys) == 0 else np.meshgrid(xs, ys)

    def leaf(self, p: tuple, a: float, ln: float, wide: float, colour: np.ndarray, shade: float, tilt: float, bend: float) -> None:
        """A lens-shaped leaf from its stalk `p` along angle `a`, curving by `bend`, with a pale midrib."""
        r = ln + 3
        X, Y = self._window(p[0] - r, p[0] + r, p[1] - r, p[1] + r)
        if X is None:
            return
        dx, dy = X + 0.5 - p[0], Y + 0.5 - p[1]
        c, s = math.cos(a), math.sin(a)
        t = (dx * c + dy * s) / ln
        q = -dx * s + dy * c - bend * ln * t * t
        half = wide * np.clip(np.sin(math.pi * np.clip(t, 0, 1) ** 0.72), 0, 1) ** 0.8
        on = (t > 0) & (t < 1) & (np.abs(q) < np.maximum(half, 0.55))
        if not on.any():
            return
        f = q[on] / np.maximum(half[on], 0.55)
        col = colour * (1 + 0.20 * np.exp(-((q[on] / 0.8) ** 2)) - 0.10 * np.sign(f) * np.minimum(np.abs(f) * 3, 1) - 0.10 * (1 - t[on]))[:, None]
        fold = 0.40 * np.sign(f) * np.minimum(np.abs(f) * 2, 1) + tilt
        self._put(X[on], Y[on], col, shade, np.stack([-s * fold, c * fold - 0.15, np.ones_like(f)], -1))

    def twig(self, pts: list, r: float, colour: np.ndarray) -> None:
        for p, q in zip(pts, pts[1:]):
            X, Y = self._window(min(p[0], q[0]) - r - 1, max(p[0], q[0]) + r + 1, min(p[1], q[1]) - 1, max(p[1], q[1]) + 1)
            if X is None:
                continue
            t = np.clip((Y + 0.5 - p[1]) / (q[1] - p[1] + 1e-9), 0, 1)
            on = np.abs(X + 0.5 - p[0] - (q[0] - p[0]) * t) < r
            self._put(X[on], Y[on], np.broadcast_to(colour, (int(on.sum()), 3)), 0.6, np.broadcast_to(np.array([0, 0, 1.0]), (int(on.sum()), 3)))

    def _put(self, x, y, col, ao, n) -> None:
        y = y % self.h
        self.rgb[y, x], self.alpha[y, x], self.ao[y, x], self.nrm[y, x] = col, 1.0, ao, n


LEAF = tuple(de.srgb(c) for c in ("#3b4324", "#69713d", "#9a9f62"))
TWIG_TONE = de.srgb("#6b6034")
# A tile's hanging twigs: (centre as a share of the tile, end as a share of TIP's height, layer 0 behind to 1 in front).
# Two locks of three or four a tile, a clear gap between them and at the tile's sides.
LOCKS = (
    ((0.09, 0.10, 0.9), (0.20, 0.36, 0.2), (0.31, 0.02, 0.6), (0.56, 0.30, 0.4), (0.68, 0.00, 1.0), (0.80, 0.18, 0.5), (0.91, 0.44, 0.1)),
    ((0.10, 0.28, 0.5), (0.21, 0.02, 1.0), (0.33, 0.16, 0.3), (0.45, 0.50, 0.1), (0.70, 0.06, 0.8), (0.82, 0.26, 0.2), (0.92, 0.10, 0.6)),
    ((0.09, 0.04, 0.7), (0.21, 0.24, 0.3), (0.46, 0.42, 0.1), (0.57, 0.12, 0.9), (0.69, 0.00, 0.5), (0.80, 0.33, 0.3)),
    ((0.10, 0.22, 0.3), (0.21, 0.00, 0.9), (0.32, 0.30, 0.5), (0.43, 0.10, 0.2), (0.66, 0.05, 0.6), (0.78, 0.26, 0.2), (0.90, 0.08, 1.0)),
)


def _twigs(k: int, tip: bool, h: int) -> list[tuple]:
    """The hanging twigs of tile `k`, back to front: (layer, foot, centre line, leaves from the top down)."""
    rng = random.Random(f"willow curtain {k} {tip}")
    out = []
    for x, end, layer in sorted(LOCKS[k], key=lambda s: s[2]):
        foot = end * h if tip else 0.0
        # A slow swing that is at rest where BODY meets TIP and where it repeats.
        cx, ph, amp = x * TILE, rng.uniform(0, 6.28), rng.uniform(2.5, 6.0)

        def at(y: float, cx=cx, ph=ph, amp=amp) -> float:
            return cx + amp * (math.sin(2 * math.pi * y / h + ph) - math.sin(ph))
        n = round((h - foot) / 12.0)
        step = (h - foot) / n
        leaves = []
        for i in reversed(range(n)):  # so a leaf lies over the foot of the one above
            y = foot + (i + 0.5) * step
            near = min(1.0, (y - foot) / 60) if tip else 1.0
            for side in (-1, 1):
                if rng.random() < 0.16:
                    continue
                yy = y + side * step * 0.25 + rng.uniform(-9, 9)
                a = -math.pi / 2 + side * math.radians(rng.triangular(-6, 64, 24) * (0.55 + 0.45 * near))
                ln = rng.uniform(20, 48) * (0.65 + 0.35 * near)
                if tip:
                    ln = min(ln, max(yy - 2, 6))
                tone = 0.16 + 0.40 * layer + rng.uniform(-0.24, 0.36)
                c = de.mix(LEAF[0], LEAF[1], np.float32(np.clip(tone * 2, 0, 1))) if tone < 0.5 else \
                    de.mix(LEAF[1], LEAF[2], np.float32(np.clip(tone * 2 - 1, 0, 1)))
                leaves.append(((at(yy), yy), a, ln, rng.uniform(1.4, 2.3), c, 0.74 + 0.26 * layer, rng.uniform(-0.35, 0.35), -side * rng.uniform(0.02, 0.14)))
        out.append((layer, foot, at, leaves))
    return out


def _curtain(k: int, tip: bool) -> tuple[_Leaves, np.ndarray]:
    """One tile of hanging twigs: the ragged tips, or the body that repeats down the card. Returns the leaves and the
    veil, 1 inside a lock."""
    h = TIP[1] if tip else BODY[1]
    p = _Leaves(h, TILE, wrap=not tip)
    veil = np.zeros((h, TILE), np.float32)
    ys, xs = np.mgrid[0:h, 0:TILE].astype(np.float32)
    # The leaves of BODY's lowest metre hang into TIP: drawn again there, so none is cut at the seam.
    over = _twigs(k, False, BODY[1]) if tip else []
    for i, (layer, foot, at, leaves) in enumerate(_twigs(k, tip, h)):
        p.twig([(at(y), y) for y in np.linspace(foot + (10 if tip else 0), h, 14)], 1.2, TWIG_TONE * (0.65 + 0.35 * layer))
        for at_, *rest in [((q[0], q[1] + h), *r) for q, *r in over[i][3]] if tip else []:
            p.leaf(at_, *rest)
        for leaf in leaves:
            p.leaf(*leaf)
        veil = np.maximum(veil, (np.abs(xs - at(h)) < VEIL_PX) * (ys > foot + 24))
    return p, veil


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#5d6a2c", 0.86)
    m.albedo[..., 3] = 1.0
    w = ATLAS
    # The trunk's foot, the mossy bark and the bare bark are one drawing.
    rng = np.random.default_rng(1201)
    h = FOOT[1] + MOSSY[1] + CLEAN[1]
    c, hgt, ao = _bark(h, w, rng)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    v, u = (y + 0.5) / FOOT[1], (x + 0.5) / w
    lumps = de.noise(2 * h, w, 36, 28, rng)[:h]
    off = np.abs((u * ROOTS + 0.5) % 1 - 0.5)  # 0 in the gully between two roots, half a unit on a root's crest
    k = np.floor(u * ROOTS + 0.5).astype(int) % ROOTS
    top = np.take(np.array((1.02, 0.55, 0.88, 0.42, 0.70), np.float32), k)
    foot = np.minimum((0.30 + (top - 0.30) * np.clip(1 - (off / 0.40) ** 2, -1, 1) - v) * 1.7, 0.7)
    foot -= 0.7 * de.smooth(off, 0.24, 0.46) * (1 - de.smooth(v, 0.1, 0.35))
    run = np.clip((y - FOOT[1]) / MOSSY[1], 0, 1)
    upper = 0.62 - np.abs(u - 0.5) * 5.2 - 1.15 * run  # along a limb's upper side, thinning up the band
    cover = np.where(y < FOOT[1], np.maximum(foot, upper - 1.2 * (1 - v)), np.maximum(upper, foot)) + 0.22 * lumps
    c = de.mix(c, c * de.srgb("#8f8468") * 1.15, 0.5 * np.clip(1 - de.smooth(v, 0.05, 0.5), 0, 1))
    c, hgt, ao, ms = _moss_on(c, hgt, ao, cover, rng)
    dw._put(m, 0, 0, c, hgt, ao, (280, 200), ms, wrap=True, pad=(0, 4), snow=0.55)
    luma = float(c[-CLEAN[1]:].mean())
    # The curtains.
    rows = slice(TIP[0] - 12, ATLAS)
    m.albedo[rows, :, :3], m.albedo[rows, :, 3] = LEAF[1] * 0.7, 0.0
    m.rough[rows], m.snow[rows], m.wet[rows] = 0.80, 0.75, 0.45
    cov = {}
    for k in range(TILES):
        parts = [_curtain(k, True), _curtain(k, False)]
        room = ATLAS - BODY[0] - BODY[1]

        def join(a: np.ndarray, b: np.ndarray) -> np.ndarray:
            return np.concatenate([a, b, b[:room]], 0)
        tip, body = parts[0][0], parts[1][0]
        alpha, veil = join(tip.alpha, body.alpha), join(parts[0][1], parts[1][1])
        rgb = join(tip.rgb, body.rgb)
        alpha[:, :2] = alpha[:, -2:] = 0.0
        at = (slice(TIP[0], ATLAS), slice(k * TILE, (k + 1) * TILE))
        m.albedo[(*at, slice(0, 3))] = de.bleed(rgb, alpha, 40)
        a = np.where(alpha > 0.5, 1.0, VEIL * veil)
        m.albedo[(*at, 3)] = a
        n = join(tip.nrm, body.nrm)
        m.normal[at] = n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5
        m.ao[at] = join(tip.ao, body.ao)
        cov[f"tip_{k}"], cov[f"body_{k}"] = de.coverage(a[: TIP[1]]), de.coverage(a[TIP[1]: TIP[1] + 176])
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"alphaCoverageByMip": cov, "cleanBarkLuma": round(luma, 3)}


# --- The skeleton ---

# Per LOD: the share of the cards kept, their width over LOD0's, the arch's lengths, and a hanging length's texels.
CARDS = ((1.0, 1.0, 3), (0.60, 1.55, 2), (0.36, 2.10, 1))


@dataclass
class Limb:
    """`pts` run from inside its parent to its tip; `r` its radii there. `curtains` are its cards."""
    pts: list[tuple[float, float, float]]
    r: tuple[float, float]
    drop: float  # the height (m) its curtains' tips hang to
    cards: int
    parent: int = -1  # the limb it leaves, or the trunk
    along: float = 0.45  # its cards leave from this share of its length on
    mossy: bool = True
    lods: int = 2  # the coarsest LOD that draws it
    longest: float = 3.4  # a card's longest fall (m)
    fan: float = 1.0  # how far round its azimuth the cards turn (1 is all the way at its tip)


@dataclass
class Tree:
    axis: list[tuple[float, float, float]]  # the trunk's centre line, from the ground to its fork
    radius: tuple[float, float]  # above the flare, at the fork
    flare: float  # height (m) at which the roots leave the trunk
    roots: list[tuple[float, float, float]]  # (azimuth in degrees, reach, half width)
    limbs: list[Limb]
    bury: float = 0.5
    width: float = 0.92  # a card's (m)
    seed: str = ""
    arch: int = CARDS[0][2]  # the arch's lengths in LOD0
    far: tuple[float, float] = CARDS[2][:2]  # LOD2's share of the cards and their width over LOD0's
    crown: Vector = field(default_factory=lambda: Vector((0, 0, 0)))


def _curve(pts: list[Vector], t: float) -> Vector:
    """The Catmull-Rom curve through `pts` at t in [0, 1]."""
    n = len(pts) - 1
    x = min(max(t, 0.0), 1.0) * n
    i = min(int(x), n - 1)
    f = x - i
    p = [pts[0] * 2 - pts[1], *pts, pts[-1] * 2 - pts[-2]]
    a, b, c, d = p[i:i + 4]
    return (b * 2 + (c - a) * f + (a * 2 - b * 5 + c * 4 - d) * f * f + (b * 3 - a - c * 3 + d) * f ** 3) * 0.5


def shoot(limbs: list[Limb], parent: int, t: float, turn: float, out: float, rise: float, fall: float, *, drop: float, cards: int,
          r: tuple[float, float] = (0.085, 0.022), lods: int = 1, **kw) -> None:
    """Adds a thin branch that leaves limb `parent` at `t` along it, turned `turn` degrees off its heading: it runs `out`
    metres, climbs `rise` and comes `fall` metres back down."""
    pts = [Vector(p) for p in limbs[parent].pts]
    p = _curve(pts, t)
    d = _curve(pts, min(t + 0.03, 1.0)) - _curve(pts, max(t - 0.03, 0.0))
    a = math.atan2(d.y, d.x) + math.radians(turn)
    q = [(p.x + math.cos(a + 0.25 * k * math.copysign(0.35, -turn)) * out * k, p.y + math.sin(a + 0.25 * k * math.copysign(0.35, -turn)) * out * k,
          p.z + rise * math.sin(math.pi * min(k * 0.95, 1.0)) ** 0.9 - fall * k * k) for k in (0.0, 0.33, 0.67, 1.0)]
    limbs.append(Limb(q, r, drop, cards, parent=parent, mossy=False, lods=lods, **kw))


def _ease(t: float, a: float = 0.0, b: float = 1.0) -> float:
    t = min(max((t - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


# A trunk's columns as shares of each root's fifth of the girth, gully to gully, and its rings below the flare as shares
# of the way down to its buried foot.
COLUMNS = ((0.0, 0.34, 0.66), (0.0, 0.5), (0.0, 0.5))
RINGS = ((0.0, 0.33, 0.66, 1.0), (0.0, 0.55, 1.0), (0.0, 1.0))
SHAFT = ((0.34, 0.68, 1.0), (0.5, 1.0), (1.0,))


def _axis(t: Tree, z: float) -> Vector:
    pts = [Vector(p) for p in t.axis]
    if z <= pts[0].z:
        return Vector((pts[0].x, pts[0].y, z))
    lo, hi = 0.0, 1.0
    for _ in range(24):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if _curve(pts, mid).z < z else (lo, mid)
    p = _curve(pts, lo)
    return Vector((p.x, p.y, z))


def _trunk(mesh: de.Mesh, t: Tree, lod: int) -> None:
    rnd = random.Random(t.seed + ":trunk")
    ph = [rnd.uniform(0, 6.28) for _ in range(6)]
    az = [math.radians(r[0]) for r in t.roots]
    count = len(t.roots)
    top = t.axis[-1][2]

    def lumpy(a: float, z: float) -> float:
        return 1 + 0.055 * math.sin(3 * a + ph[0] + 0.8 * z) + 0.045 * math.sin(5 * a + ph[1] - 0.6 * z) + 0.035 * math.sin(2 * a + ph[2] + 1.4 * z)

    def column(i: int, f: float) -> float:
        before = az[i] - (az[i] - az[i - 1]) % (2 * math.pi) / 2
        after = az[i] + (az[(i + 1) % count] - az[i]) % (2 * math.pi) / 2
        return before + (az[i] - before) * f * 2 if f <= 0.5 else az[i] + (after - az[i]) * (f * 2 - 1)
    cols = [(i, f) for i in range(count) for f in COLUMNS[lod]] + [(count - 1, 1.0)]
    pts, uvs, arc = [], [], 0.0
    for q in reversed(RINGS[lod]):
        # It swells toward the ground, most at the roots.
        z = t.flare - (t.flare + t.bury) * q
        c, row = _axis(t, max(z, 0.0)), []
        low = min(max(1 - z / t.flare, 0.0), 1.15)
        for i, f in cols:
            a = column(i, f)
            r = t.radius[0] * lumpy(a, z) * (1 + low * low * (0.16 + 0.34 * math.sin(math.pi * f) ** 2))
            row.append(Vector((c.x + math.cos(a) * r, c.y + math.sin(a) * r, z)))
        if pts:
            arc += sum((a - b).length for a, b in zip(row, pts[-1])) / len(row)
        pts.append(row)
        uvs.append(arc)
    foot = uvs[-1]
    uvs = [2 + (FOOT[1] - 4) * a / foot for a in uvs]
    line = [Vector(p) for p in t.axis]
    steps = []
    for s in SHAFT[lod]:
        z = t.flare + (top - t.flare) * s
        r = t.radius[0] + (t.radius[1] - t.radius[0]) * s ** 0.8
        steps.append([_axis(t, z) + Vector((math.cos(column(i, f)), math.sin(column(i, f)), 0)) * r * lumpy(column(i, f), z) for i, f in cols])
        up = (z - t.flare) * 215
        uvs.append(BAND[1] - abs(up - (BAND[1] - FOOT[1])))
    # The wood closes over the fork: a dome that the limbs leave from, with no ledge round them.
    up = (line[-1] - line[-2]).normalized() * t.radius[1]
    if lod == 0:
        steps.append([_axis(t, top) + up * 0.62 + (p - _axis(t, top)) * 0.62 for p in steps[-1]])
        uvs.append(uvs[-1] - t.radius[1] * 0.72 * 215)
    pts += steps
    centre = _axis(t, top) + up * (0.95 if lod == 0 else 0.7)
    normals = dw.lifted(dw.grid_normals(pts, True), 0.45)
    us = [(i + f) / count * ATLAS for i, f in cols]

    def corner(j: int, k: int):
        return pts[j][k], (us[k] / ATLAS, uvs[j] / ATLAS), normals[j][k], (0.0, 0.0)
    for j in range(len(pts) - 1):
        for k in range(len(cols) - 1):
            dw.quad(mesh, [corner(j, k), corner(j, k + 1), corner(j + 1, k + 1), corner(j + 1, k)], 1)
    j = len(pts) - 1
    for k in range(len(cols) - 1):
        a, b = corner(j, k), corner(j, k + 1)
        dw.tri(mesh, (a, b, (centre, ((us[k] + us[k + 1]) / 2 / ATLAS, (uvs[j] + 24) / ATLAS), UP, (0.0, 0.0))), 1)


ROOT_PATH = ((4, 5), (3, 3), (3, 1))  # a root's sides and lengths per LOD


def _roots(mesh: de.Mesh, t: Tree, lod: int) -> None:
    """The roots: they leave the trunk's swollen foot, wander out over the ground and dip under it."""
    sides, steps = ROOT_PATH[lod]
    rnd = random.Random(t.seed + ":roots")
    for i, (deg, reach, half) in enumerate(t.roots):
        a, bend = math.radians(deg), rnd.choice((-1, 1)) * rnd.uniform(0.16, 0.30)
        d = Vector((math.cos(a), math.sin(a), 0))
        s = Vector((-d.y, d.x, 0))
        r0 = t.radius[0]
        path = [d * (r0 * 0.55) + UP * (t.flare * 0.62), d * (r0 * 1.12) + UP * (t.flare * 0.26),
                d * (r0 + (reach - r0) * 0.45) + s * (bend * reach * 0.30) + UP * 0.07,
                d * (r0 + (reach - r0) * 0.78) - s * (bend * reach * 0.22) - UP * 0.02, d * reach + s * (bend * reach * 0.5) - UP * 0.36]
        rings, norms, vs, last, run = [], [], [], None, 0.0
        for j in range(steps + 1):
            f = j / steps
            p, q = _curve(path, f), _curve(path, min(f + 0.03, 1)) - _curve(path, max(f - 0.03, 0))
            q = q.normalized()
            run += (p - last).length if last is not None else 0.0
            last = p
            e1 = UP.cross(q).normalized()
            e2 = q.cross(e1)
            r = half * (0.95 - 0.68 * f ** 0.8)
            ring, nn = [], []
            for k in range(sides + 1):
                b = 2 * math.pi * (k % sides) / sides - math.pi / 2
                n = e1 * math.cos(b) + e2 * math.sin(b)
                ring.append(p + e1 * math.cos(b) * r + e2 * math.sin(b) * r * 1.25)
                nn.append(n)
            rings.append(ring)
            norms.append(nn)
            vs.append(run)
        norms = dw.lifted(norms, 0.45)

        def corner(j: int, k: int):
            f = k / sides
            v = BAND[0] + 40 - (BAND[0] + 34) * vs[j] / vs[-1]
            return rings[j][k], (i / ROOTS + 0.1 + (f - 0.5) * 0.42, v / ATLAS), norms[j][k], (0.0, 0.0)
        for j in range(steps):
            for k in range(sides):
                dw.quad(mesh, [corner(j, k), corner(j, k + 1), corner(j + 1, k + 1), corner(j + 1, k)], 2 + i)


SIDES = ((6, 4, 3), (3, 3, 3))  # a limb's sides per LOD, thick and thin
STEPS = ((5, 3, 2), (3, 2, 1))  # and its lengths


def _sway(t: float, thin: bool) -> float:
    """A limb's wind U at `t` along it: a stiff arm whose end gives a little."""
    return (0.30 if thin else 0.20) * t * t


class _Bough:
    """A limb's curve with its radius and wind weight."""

    def __init__(self, tree: Tree, i: int, bases: list["_Bough"]) -> None:
        limb = tree.limbs[i]
        self.limb, self.thin = limb, limb.r[0] < 0.13
        self.pts = [Vector(p) for p in limb.pts]
        self.phase = random.Random(f"{tree.seed}:phase:{i}").random()
        if limb.parent < 0:
            self.pts[0] = _axis(tree, self.pts[0].z - 0.75)
        self.base = 0.0
        if limb.parent >= 0:
            b = bases[limb.parent]
            near = min(range(41), key=lambda k: (b.at(k / 40) - self.pts[0]).length)
            self.base, self.phase = b.sway(near / 40), b.phase
        self.length = sum((self.at((k + 1) / 24) - self.at(k / 24)).length for k in range(24))

    def at(self, t: float) -> Vector:
        return _curve(self.pts, t)

    def dir(self, t: float) -> Vector:
        return (self.at(min(t + 0.02, 1)) - self.at(max(t - 0.02, 0))).normalized()

    def radius(self, t: float) -> float:
        a, b = self.limb.r
        return (a + (b - a) * t ** 0.75) * (1.0 if self.thin else 0.62 + 0.38 * _ease(t, 0.0, 0.16))

    def sway(self, t: float) -> float:
        return min(self.base + _sway(t, self.thin), 0.45)


def _bough(mesh: de.Mesh, b: _Bough, lod: int, group: int) -> None:
    sides, steps = SIDES[b.thin][lod], STEPS[b.thin][lod]
    rings, norms = [], []
    fat = (1.0, 1.1, 1.35)[lod]
    for j in range(steps + 1):
        t = (j / steps) ** 0.9
        p, d = b.at(t), b.dir(t)
        e1 = UP.cross(d)
        e1 = e1.normalized() if e1.length > 0.12 else Vector((0.3, 0.9, 0)).cross(d).normalized()
        e2 = d.cross(e1)
        ring, nn = [], []
        for s in range(sides + 1):
            a = 2 * math.pi * (s % sides) / sides - math.pi / 2  # from the underside round
            n = e1 * math.cos(a) + e2 * math.sin(a)
            ring.append(p + n * b.radius(t) * fat)
            nn.append(n)
        rings.append(ring)
        norms.append(nn)
    normals = dw.lifted(norms, 0.45)

    def corner(j: int, s: int):
        t = (j / steps) ** 0.9
        # Its girth's own share of the strip, round the moss for a limb; its lengths go up the band and back by turns.
        wide = min(math.pi * b.radius(t) * 420 / ATLAS, 0.5)
        uv = ((0.5 if b.limb.mossy else BARE) + (2 * s / sides - 1) * wide, BAND[j % 2] / ATLAS)
        return rings[j][s], uv, normals[j][s], (b.sway(t), b.phase)
    for j in range(steps):
        for s in range(sides):
            dw.quad(mesh, [corner(j, s), corner(j, s + 1), corner(j + 1, s + 1), corner(j + 1, s)], group)
    if lod < 2:
        tip = b.at(1.0) + b.dir(1.0) * b.radius(1.0) * 2
        for s in range(sides):
            a, c = corner(steps, s), corner(steps, s + 1)
            dw.tri(mesh, (a, c, (tip, ((a[1][0] + c[1][0]) / 2, a[1][1] + 6 / ATLAS), b.dir(1.0), a[3])), group)


@dataclass
class Card:
    """A curtain: where it leaves its limb, which way it leans out, how steeply it starts and how long it is."""
    at: Vector
    az: float
    rise: float
    arch: float
    length: float
    twist: float
    width: float
    tile: int
    flip: int
    sway: float
    phase: float
    bough: int


def _cards(t: Tree, boughs: list[_Bough], floor) -> list[Card]:
    """Every curtain of the tree in the order LODs drop them: the ones kept longest come first on each limb.
    `floor(x, y)` is the lowest height a tip may hang to there."""
    out = []
    for i, b in enumerate(boughs):
        limb = b.limb
        rng = random.Random(f"{t.seed}:cards:{i}")
        n = limb.cards
        order = sorted(range(n), key=lambda k: (k * 0.6180339) % 1.0)
        for k in range(n):
            s = (order[k] + 0.5) / n  # along the bearing part of the limb, tip last
            u = limb.along + (1 - limb.along) * min(1.0, s * 1.25)
            p, d = b.at(u), b.dir(u)
            heading = math.atan2(d.y, d.x)
            side = 1 if k % 2 else -1
            # Off the limb's sides near its foot, all round at its tip.
            spread = math.radians(88) if s < 0.55 else math.radians(rng.uniform(0, 165) * limb.fan)
            az = heading + side * spread + rng.uniform(-0.35, 0.35)
            arch = rng.uniform(0.65, 1.30)
            rise = math.radians(rng.uniform(-8, 34))
            fall = p.z + 0.30 - max(limb.drop, 0.0)
            ln = min(limb.longest, fall) * (1 - 0.42 * rng.random() ** 1.6) + arch * 0.35
            c = Card(p + UP * b.radius(u) * 0.5, az, rise, arch, max(ln, TIP_M + 0.35), rng.uniform(-0.55, 0.55), t.width * rng.uniform(0.84, 1.06),
                     rng.randrange(TILES), rng.choice((-1, 1)), b.sway(u), (b.phase + rng.uniform(-0.10, 0.10)) % 1.0, i)
            for _ in range(60):  # shorten it until its tips clear the ground, at its widest LOD
                tip = _hang(c, 1)[-1][0]
                half = c.width * t.far[1] / 2
                low = max(floor(tip.x + k_, tip.y) for k_ in (-half, 0.0, half))
                if tip.z >= low:
                    out.append(c)
                    break
                c.length -= max(low - tip.z, 0.03)
                if c.length < TIP_M + 0.1:
                    break
    return out


def _hang(c: Card, arch_rows: int, seams: bool = True) -> list[tuple[Vector, float, float]]:
    """A card's rows from its limb to its tips: (centre, the way it runs down in radians below level, metres from its
    tip). A row lies on every seam of the strip, unless the card draws it once, stretched."""
    marks = {0.0, TIP_M, c.length} if seams else {0.0, c.length}
    x = TIP_M + BODY_M
    while seams and x < c.length - 0.12:
        marks.add(x)
        x += BODY_M
    for k in range(1, arch_rows):
        y = c.length - c.arch * 1.15 * k / (arch_rows - 0.5)
        if all(abs(y - m) > 0.22 for m in marks) and y > 0.4:
            marks.add(y)
    rows = sorted(marks, reverse=True)
    out, p, s, e = [], c.at.copy(), 0.0, c.rise
    d = Vector((math.cos(c.az), math.sin(c.az), 0))
    step = 0.02
    for y in rows:
        while s < c.length - y - 1e-6:
            h = min(step, c.length - y - s)
            e = c.rise - (c.rise + math.radians(87)) * _ease((s + h / 2) / (c.arch * 1.35))
            p = p + (d * math.cos(e) + UP * math.sin(e)) * h
            s += h
        out.append((p.copy(), e, y))
    return out


def _curtains(mesh: de.Mesh, t: Tree, cards: list[Card], lod: int, group: int) -> int:
    keep, wide, arch_rows = CARDS[lod] if lod < 2 else (*t.far, CARDS[2][2])
    seen: dict[int, int] = {}
    total = {i: sum(c.bough == i for c in cards) for i in {c.bough for c in cards}}
    drawn = 0
    for c in cards:
        seen[c.bough] = seen.get(c.bough, 0) + 1
        if seen[c.bough] > max(1, round(total[c.bough] * keep)):
            continue
        rows = _hang(c, arch_rows + 1 if lod else t.arch, seams=lod == 0)
        d = Vector((math.cos(c.az), math.sin(c.az), 0))
        across = Vector((-d.y, d.x, 0))
        across = across * math.cos(c.twist) + d * math.sin(c.twist)
        x0 = c.tile * TILE
        lines = []
        for j, (p, e, y) in enumerate(rows):
            f = 1 - y / c.length
            # A card's twigs leave the limb close together and spread as they fall.
            w = c.width * wide * (0.24 + 0.76 * _ease(f, 0.0, 0.42))
            turned = Vector((-d.y, d.x, 0)).lerp(across, _ease(f, 0.0, 0.4)).normalized()
            face = (d * math.sin(-e) + UP * math.cos(e)).normalized() if e < 0 else (UP * math.cos(e) - d * math.sin(e)).normalized()
            line = []
            for s in (-0.5, 0.5):
                q = p + turned * w * s
                dome = ((q - t.crown).normalized() + UP * 0.85).normalized()
                n = (dome * 0.80 + face * 0.22).normalized()
                sway = c.sway + (max(math.sqrt(min(c.length / LONG, 1.0)), c.sway) - c.sway) * f ** 0.8
                line.append((q, (x0 + 1 + (TILE - 2) * (0.5 + s * c.flip)) / ATLAS, y, n, (min(sway, 1.0), c.phase)))
            lines.append(line)
        for a, b in zip(lines, lines[1:]):
            # Between two seams the strip runs unbroken: BODY repeats, TIP is the last metre.
            hi, lo = a[0][2], b[0][2]
            turn = 0 if hi <= TIP_M + 1e-6 else math.floor((lo - TIP_M) / BODY_M + 1e-4)

            def corner(v):
                y = v[2] * PX - turn * BODY[1] if lod == 0 else v[2] / c.length * (TIP[1] + BODY[1])
                return v[0], (v[1], (TIP[0] + y) / ATLAS), v[3], v[4]
            q = [corner(b[0]), corner(b[1]), corner(a[1]), corner(a[0])]
            mesh.face(q, 1, group)
        group += 1
        drawn += 1
    return drawn


def meshes(t: Tree, floor) -> tuple[list[de.Mesh], dict]:
    """The three LODs as mesh collectors, and counts."""
    boughs: list[_Bough] = []
    for i in range(len(t.limbs)):
        boughs.append(_Bough(t, i, boughs))
    cards = _cards(t, boughs, floor)
    out, stats = [], {"cards": []}
    for lod in range(3):
        m = de.Mesh()
        _trunk(m, t, lod)
        _roots(m, t, lod)
        for i, b in enumerate(boughs):
            if b.limb.lods >= lod:
                _bough(m, b, lod, 10 + i)
        stats["cards"].append(_curtains(m, t, cards, lod, 100))
        out.append(m)
    return out, stats


def build(piece: str, out: pathlib.Path, generator: str, t: Tree, floor, collider: list[tuple[float, float]]) -> None:
    """`collider` is the trunk's (height, reach round its axis) up to where a walker's head is."""
    import bmesh
    import bpy
    scene.reset_scene(piece)
    t.seed = piece
    mats = [materials.pbr_material(f"{piece}_bark", materials.srgb("#7d7166"), 0.86),
            materials.pbr_material(f"{piece}_leaves", materials.srgb("#66742f"), 0.80)]
    ms, stats = meshes(t, floor)
    lods = [m.object(f"{piece}_lod{i}", mats) for i, m in enumerate(ms)]
    bm = bmesh.new()
    for z, r in collider:
        c = _axis(t, z)
        for k in range(10):
            a = 2 * math.pi * k / 10
            bm.verts.new((c.x + r * math.cos(a), c.y + r * math.sin(a), z))
    bmesh.ops.convex_hull(bm, input=bm.verts)
    me = bpy.data.meshes.new(f"{piece}_hull")
    bm.to_mesh(me)
    bm.free()
    col = scene.link(bpy.data.objects.new(f"{piece}_hull", me))
    maps, cov = atlas()
    slot = [[sum(m == s for _, m in x.faces) for s in (0, 1)] for x in ms]
    de.finish(piece, out, generator, lods, col, maps, SIZES, {}, {**cov, **stats, "slotTris": slot, "buryM": t.bury})
