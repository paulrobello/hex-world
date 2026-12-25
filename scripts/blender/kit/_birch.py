"""The dwarf birch (refs: assets-source/refs/tundra ref-3): a low, wide shrub of thin dark twisting stems
that fork, carrying clusters of small round toothed leaves over their outer half. Scripted, no Cycles bake.

Two slots on one 512 px atlas drawn in numpy. `leaves` is alpha-tested: four clusters (2 x 2 tiles, each
growing up from its bottom centre) and an opaque leafy patch for the far LODs' core. `stems` is opaque
bark, a slot of its own because the autumn tint reaches every alpha-tested slot and would redden the wood.
A cluster is mostly leaf (`alphaCoverageByMip`), so its mips stay solid and the crown does not sparkle at
play distance. TEXCOORD_1 `wind` follows the plant convention: U 0 at the ground rising to 1 at the tips,
V one phase per stem with all it carries, so a leaf never leaves its twig."""
from __future__ import annotations

import math
import pathlib
import random

import bpy
import numpy as np
from mathutils import Vector

import _desert as de
from lib import collider, geom, materials, scene

ATLAS, TILE = 512, 232
COL = (TILE + 4, ATLAS - TILE - 4)  # px columns of the opaque middle band
BARK_V = (6, 240)
LEAF_V = (272, 506)
CORE_V = (470, 506)  # the far LODs' core: one flat leaf green, sampled over a few texels
SIZES = {"albedo": 512, "normal": 512, "orm": 256, "masks": 256}
UP = Vector((0, 0, 1))


def _origin(k: int) -> tuple[int, int]:
    return (k % 2) * (ATLAS - TILE), (k // 2) * (ATLAS - TILE)


def _leaf(shape: tuple[int, int], at: tuple[float, float], r: float, turn: float, squash: float):
    """A round toothed leaf: (window, inside, along its midrib -1..1, across -1..1)."""
    x0, x1 = max(0, int(at[0] - r - 3)), min(shape[1], int(at[0] + r + 4))
    y0, y1 = max(0, int(at[1] - r - 3)), min(shape[0], int(at[1] + r + 4))
    if x0 >= x1 or y0 >= y1:
        return None
    ys, xs = np.mgrid[y0:y1, x0:x1]
    dx, dy = xs + 0.5 - at[0], ys + 0.5 - at[1]
    c, s = math.cos(turn), math.sin(turn)
    al, ac = (dx * c + dy * s) / r, (-dx * s + dy * c) / (r * squash)
    th = np.arctan2(ac, al)
    saw = np.abs(((th * 13 / (2 * math.pi)) % 1.0) - 0.35) / 0.65  # blunt teeth, leaning to the tip
    edge = 0.97 - 0.10 * saw - 0.10 * np.exp(-(((np.abs(th) - math.pi) / 0.3) ** 2))
    return (ys, xs), np.hypot(al, ac) < edge, al, ac


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#5f7a3a", 0.86)
    m.albedo[..., 3] = 0.0
    m.snow[:], m.wet[:] = 0.6, 0.5
    nrng, rng = np.random.default_rng(23), random.Random("birch_dwarf atlas")
    lo, mid, hi, twig = (de.srgb(c) for c in ("#3f5528", "#567232", "#7b954c", "#5a473c"))

    def paint(h: int, w: int, leaves: list, lines: list) -> tuple:
        rgb = np.empty((h, w, 3), np.float32)
        rgb[:] = lo * 0.8
        alpha, ao = np.zeros((h, w), np.float32), np.full((h, w), 0.55, np.float32)
        nrm = np.zeros((h, w, 3), np.float32)
        nrm[..., 2] = 1.0
        for p, q, r in lines:
            s = de.stroke((h, w), p, q, r, r * 0.85)
            if s:
                (ys, xs), c, _ = s
                on = c > 0.4
                rgb[ys[on], xs[on]], alpha[ys[on], xs[on]] = lo * 0.9, 1.0  # green, so autumn turns it with its leaves
        for i, (p, r, turn, squash) in enumerate(leaves):
            layer = i / max(len(leaves) - 1, 1)
            s = _leaf((h, w), p, r, turn, squash)
            if s is None:
                continue
            (ys, xs), on, al, ac = s
            tone = 0.34 + 0.28 * layer + rng.uniform(-0.13, 0.15)
            c = de.mix(lo, mid, np.float32(min(tone * 2, 1))) if tone < 0.5 else de.mix(mid, hi, np.float32(min(tone * 2 - 1, 1)))
            rib = np.exp(-((ac * r / 1.1) ** 2))
            veins = np.exp(-(((((al - 0.7 * np.abs(ac)) * 3.2) % 1.0 - 0.5) * r / 3.2 / 1.0) ** 2)) * (np.abs(ac) > 0.05)
            col = c * (1 + 0.16 * rib + 0.09 * veins - 0.12 * de.smooth(np.hypot(al, ac), 0.75, 1.0))[..., None]
            tilt = (rng.uniform(-0.3, 0.3), rng.uniform(-0.3, 0.3))
            fold = -0.28 * np.sign(ac) * de.smooth(np.abs(ac), 0.0, 0.25)
            n = np.stack([tilt[0] - fold * math.sin(turn), tilt[1] + fold * math.cos(turn), np.ones_like(al)], -1)
            # What lies just behind a leaf's rim sits in its shade.
            sh = _leaf((h, w), (p[0] + 2, p[1] - 3), r * 1.08, turn, squash)
            if sh:
                (sy, sx), son, _, _ = sh
                rgb[sy[son], sx[son]] *= 0.82
            rgb[ys[on], xs[on]], nrm[ys[on], xs[on]] = col[on], n[on]
            alpha[ys[on], xs[on]], ao[ys[on], xs[on]] = 1.0, 0.68 + 0.32 * layer
        return rgb, alpha, ao, nrm / np.linalg.norm(nrm, axis=-1, keepdims=True) * 0.5 + 0.5

    cov = {}
    for k in range(4):
        x0, y0 = _origin(k)
        t = TILE
        # Leaf centres: best candidates inside an egg whose wide end is up, so they pack evenly.
        pts: list[tuple[float, float]] = []
        for _ in range(8):
            best = None
            for _ in range(24):
                a, d = rng.uniform(0, 6.28), math.sqrt(rng.random())
                y = t * 0.54 + t * 0.32 * d * math.sin(a)
                x = t * 0.5 + t * 0.32 * d * math.cos(a)
                gap = min((math.hypot(x - q[0], y - q[1]) for q in pts), default=99)
                if best is None or gap > best[0]:
                    best = (gap, (x, y))
            pts.append(best[1])
        pts.sort(key=lambda p: -abs(p[0] - t / 2) + rng.uniform(-30, 30))
        leaves = [(p, rng.uniform(40, 48), math.atan2(p[1] - t * 0.12, p[0] - t * 0.5) + rng.uniform(-0.5, 0.5),
                   rng.uniform(0.72, 1.0)) for p in pts]
        root = (t * 0.5, 2.0)
        lines = [(root, (t * 0.5, t * 0.55), 4.5)] + [((t * 0.5, t * 0.3), p, 3.5) for p in pts]
        rgb, alpha, ao, nrm = paint(t, t, leaves, lines)
        alpha[-3:], alpha[:, :3], alpha[:, -3:] = 0.0, 0.0, 0.0
        sl = (slice(y0, y0 + t), slice(x0, x0 + t))
        m.albedo[(*sl, slice(0, 3))], m.albedo[(*sl, 3)] = de.bleed(rgb, alpha, 24), alpha
        m.normal[sl], m.ao[sl] = nrm, ao
        cov[f"tile_{k}"] = de.coverage(alpha)
    # The middle band, opaque: bark below, leaves packed solid above.
    w = COL[1] - COL[0] + 8
    x = slice(COL[0] - 4, COL[0] - 4 + w)
    streak = de.noise(ATLAS, w, 9, 2, nrng)
    m.albedo[:, x, :3] = twig * (1 + 0.20 * streak + 0.10 * de.noise(ATLAS, w, 24, 8, nrng))[..., None]
    m.albedo[:, x, 3] = 1.0
    m.normal[:, x], m.ao[:, x] = de.normal_of(0.0010 * streak, 500.0), 1.0
    h = ATLAS - LEAF_V[0] + 6
    leaves = [((rng.uniform(0, w), rng.uniform(0, h)), rng.uniform(34, 44), rng.uniform(0, 6.28), rng.uniform(0.75, 1)) for _ in range(60)]
    rgb, _, ao, nrm = paint(h, w, leaves, [])
    at = (slice(ATLAS - h, ATLAS), x)
    m.albedo[(*at, slice(0, 3))], m.normal[at], m.ao[at] = rgb, nrm, ao
    flat = (slice(CORE_V[0] - 6, ATLAS), x)
    m.albedo[(*flat, slice(0, 3))], m.normal[flat], m.ao[flat] = de.mix(mid, hi, np.float32(0.25)), (0.5, 0.5, 1.0), 1.0
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"alphaCoverageByMip": cov}


def _walk(rng: random.Random, p: Vector, az: float, el: float, ln: float, steps: int, lift: float, kink: float) -> list[Vector]:
    """A twisting run: each step turns a little, alternately, and bends toward the light."""
    pts, side = [p.copy()], rng.choice((-1, 1))
    for s in range(steps):
        a = az + side * kink * rng.uniform(0.5, 1.2)
        e = min(el + lift * (s + 0.5) / steps + rng.uniform(-0.25, 0.25) * kink, math.radians(86))
        side = -side
        p = p + Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) * ln / steps
        pts.append(p.copy())
    return pts


def grow(piece: str, stems: list[tuple]) -> list[dict]:
    """The skeleton. A stem is (azimuth, elevation at the root (degrees), length, root distance, radius,
    twigs); each twig leaves its stem between a third and nine tenths of the way up."""
    out = []
    for i, (az, el, ln, root, radius, twigs) in enumerate(stems):
        rng = random.Random(f"{piece}:{i}")
        a = math.radians(az)
        start = Vector((math.cos(a) * root, math.sin(a) * root, -0.14))
        body = _walk(rng, start, a, math.radians(el), ln + 0.14, 5, math.radians(26), 0.42)
        runs = [{"pts": body, "r": radius, "stem": True}]
        for k in range(twigs):
            t = (0.30 + 0.55 * (k + rng.uniform(0.15, 0.85)) / twigs) * 5
            j = min(int(t), 4)
            foot = body[j].lerp(body[j + 1], t - j)
            d = body[j + 1] - body[j]
            base = math.atan2(d.y, d.x) + (1 if k % 2 else -1) * rng.uniform(0.7, 1.35)
            e = math.asin(max(-1, min(1, d.normalized().z)))
            runs.append({"pts": _walk(rng, foot, base, e * 0.75, ln * rng.uniform(0.40, 0.62), 3, math.radians(30), 0.45),
                         "r": radius * 0.55, "stem": False})
        out.append({"runs": runs, "phase": rng.random()})
    return out


def _tube(mesh: de.Mesh, pts: list[Vector], r: float, sides: int, group: int, wind) -> None:
    n, rings, run = len(pts), [], 0.0
    for i, p in enumerate(pts):
        d = (pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)]).normalized()
        e1 = (d.cross(Vector((0.31, 0.95, 0.05)))).normalized()
        e2, rr = d.cross(e1), r * (1 - 0.72 * i / (n - 1))
        run += (p - pts[i - 1]).length if i else 0.0
        v = (BARK_V[0] + (run * 300) % (BARK_V[1] - BARK_V[0] - 100) if i == 0 else BARK_V[0] + min(run * 180, BARK_V[1] - BARK_V[0])) / ATLAS
        ring = []
        for s in range(sides + 1):
            a = 2 * math.pi * s / sides
            nn = e1 * math.cos(a) + e2 * math.sin(a)
            ring.append((p + nn * rr, ((COL[0] + (COL[1] - COL[0]) * s / sides) / ATLAS, v), nn, wind(p)))
        rings.append(ring)
    for a, b in zip(rings, rings[1:]):
        for s in range(sides):
            mesh.face([a[s], a[s + 1], b[s + 1], b[s]], 1, group)


def _mesh(piece: str, lod: int, plants: list[dict], mats: list, reach: float, *, size: float, cards: int, rows: int,
          stem_pts: tuple, twig_pts: tuple | None, sides: int, core: float, centre: Vector) -> bpy.types.Object:
    mesh, group = de.Mesh(), 1

    def weight(p: Vector) -> float:
        return 0.0 if p.z <= 0.0 else min(1.0, (p.length / reach) ** 1.1)

    for si, plant in enumerate(plants):
        phase = plant["phase"]

        def wind(p: Vector) -> tuple[float, float]:
            return weight(p), phase

        for ri, run in enumerate(plant["runs"]):
            pts = run["pts"]
            keep = stem_pts if run["stem"] else twig_pts
            if keep:
                _tube(mesh, [pts[i] for i in keep], run["r"], sides, group, wind)
                group += 1
            rng = random.Random(f"{piece}:{si}:{ri}")
            last = len(pts) - 1
            for c in range(cards):
                # The first card tips the run, the rest sit back along its outer half and lean off it.
                t = last * (1 - (0.34 if run["stem"] else 0.66) * c / max(cards, 1)) - (0.12 if c == 0 else rng.uniform(0, 0.25))
                i = min(int(t), last - 1)
                foot = pts[i].lerp(pts[i + 1], t - i)
                d = (pts[i + 1] - pts[i]).normalized()
                e1 = d.orthogonal().normalized()
                a = 2.4 * c + 6.28 * rng.random()
                off = e1 * math.cos(a) + d.cross(e1) * math.sin(a)
                up = (d * (1.0 if c == 0 else 0.4) + off * (0.25 if c == 0 else 1.0) + UP * 0.25).normalized()
                w = size * rng.uniform(0.85, 1.12)
                side = up.cross(off).normalized()
                face = side.cross(up)
                x0, y0 = _origin(rng.randrange(4))
                flip = rng.choice((-1, 1))
                grid = []
                for r in range(rows + 1):
                    v = r / rows
                    q = foot + up * w * (v - 0.06) + face * w * 0.18 * v * v
                    line = []
                    for s in (-0.5, 0.5):
                        p = q + side * w * s
                        dome = ((p - centre).normalized() + UP * 0.9).normalized()
                        nrm = (dome * 0.86 + face * 0.14 * (1 if face.dot(dome) >= 0 else -1)).normalized()
                        line.append((p, ((x0 + 1 + (TILE - 2) * (0.5 + s * flip)) / ATLAS, (y0 + 1 + (TILE - 2) * v) / ATLAS), nrm, wind(p)))
                    grid.append(line)
                for lo, hi in zip(grid, grid[1:]):
                    mesh.face([lo[0], lo[1], hi[1], hi[0]], 0, group)
                group += 1
    if core:
        # Opaque leaf mass inside the crown: a card that shrinks under a pixel drops out of the alpha test.
        tips = [run["pts"][-1] for plant in plants for run in plant["runs"]]
        k, rings = 7, []
        ext = [max((max(0.0, (t - centre).dot(Vector((math.cos(a), math.sin(a), 0)))) for t in tips), default=0) for a in
               (2 * math.pi * j / k for j in range(k))]
        high = max(t.z for t in tips) - centre.z
        for f, z in ((0.62, -0.42 * centre.z), (0.80, 0.25 * high), (0.0, 0.86 * high)):
            ring = []
            for j in range(k + 1):
                a = 2 * math.pi * j / k
                e = ext[j % k] * f * core
                p = Vector((centre.x + math.cos(a) * e, centre.y + math.sin(a) * e, centre.z + z * (core if z > 0 else 1)))
                n = ((p - centre).normalized() + UP * 0.6).normalized()
                u = (COL[0] + COL[1]) / 2 + 2 * math.sin(a)  # a few texels, so it always reads the top mip
                ring.append((p, (u / ATLAS, ((CORE_V[0] + CORE_V[1]) / 2 + 2 * math.cos(a) + (2 if f == 0.8 else 0)) / ATLAS),
                             n, (weight(p), 0.5)))
            rings.append(ring)
        for lo, hi in zip(rings, rings[1:]):
            for j in range(k):
                mesh.face([lo[j], lo[j + 1], hi[j + 1], hi[j]], 0, group)
    return mesh.object(f"{piece}_lod{lod}", mats)


def build(piece: str, out: pathlib.Path, generator: str, *, stems: list[tuple], size: float, tall: float,
          cards: tuple[int, int, int] = (5, 3, 1)) -> None:
    """`tall` scales the skeleton to that height (m) with its leaves on."""
    scene.reset_scene(piece)
    mats = [materials.pbr_material(f"{piece}_leaves", materials.srgb("#5f7a3a"), 0.86),
            materials.pbr_material(f"{piece}_stems", materials.srgb("#4b3b32"), 0.86)]
    plants = grow(piece, stems)
    every = [p for s in plants for r in s["runs"] for p in r["pts"]]
    k = (tall - 0.62 * size) / max(p.z for p in every)
    for s in plants:
        for r in s["runs"]:
            r["pts"] = [Vector((p.x * k, p.y * k, p.z * k if p.z > 0 else p.z)) for p in r["pts"]]
    tips = [r["pts"][-1] for s in plants for r in s["runs"]]
    mean = sum(tips, Vector()) / len(tips)
    centre = Vector((mean.x, mean.y, 0.38 * tall))
    reach = max(t.length for t in tips) + 0.5 * size
    common = {"reach": reach, "centre": centre}
    lods = [
        _mesh(piece, 0, plants, mats, size=size, cards=cards[0], rows=1, stem_pts=(0, 1, 2, 3, 4, 5), twig_pts=(0, 1, 3), sides=3,
              core=0.0, **common),
        _mesh(piece, 1, plants, mats, size=size * 1.65, cards=cards[1], rows=1, stem_pts=(0, 2, 5), twig_pts=None, sides=3, core=0.80, **common),
        _mesh(piece, 2, plants, mats, size=size * 2.7, cards=cards[2], rows=1, stem_pts=(0, 4), twig_pts=None, sides=3, core=0.92, **common)]
    # The collider: the crown's outline, a sixth in from its leaf tips, from the ground to its shoulder.
    vs = [v.co for v in lods[0].data.vertices if v.co.z > 0]
    hull = de.prism(f"{piece}_outline", 1.0, 0.0, 0.8 * tall, 12)
    for v in hull.data.vertices:
        d = Vector((v.co.x, v.co.y, 0)).normalized()
        r = 0.84 * max(p.dot(d) for p in vs)
        v.co.x, v.co.y = d.x * r, d.y * r
    col = collider.collider_from(hull, "hull", f"{piece}_hull")
    bpy.data.objects.remove(hull, do_unlink=True)
    maps, cov = atlas()
    de.finish(piece, out, generator, lods, col, maps, SIZES, {},
              {**cov, "stems": len(stems), "slotTris": [[sum(p.material_index == s for p in o.data.polygons) for s in (0, 1)] for o in lods],
               "tris": [geom.tri_count(o) for o in lods]})
