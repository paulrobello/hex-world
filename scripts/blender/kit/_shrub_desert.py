"""The dry desert shrub (refs: assets-source/refs/desert ref-3 for the open, twiggy build, ref-1 for the
grey-green leafy look at play distance): a sagebrush-like fan of woody branches carrying sprays of
small narrow grey-green leaves. Scripted, no Cycles bake.

One alpha-tested slot on a 512 px atlas drawn in numpy: four sprays (2 x 2 tiles, each growing up from
its bottom centre) with an opaque bark column between them for the branch tubes, so the shrub is one
draw. TEXCOORD_1 `wind` follows the plant convention (`_shrub.wind_u`): U 0 at the ground rising to 1
at the tips, V a phase per spray and per branch."""
from __future__ import annotations

import math
import pathlib
import random

import numpy as np
from mathutils import Vector

import _desert as de
from lib import materials, scene

ATLAS, TILE = 512, 240
BARK = (244, 268)  # px columns of the bark
SIZES = {"albedo": 512, "normal": 512, "orm": 256, "masks": 256}


def _origin(k: int) -> tuple[int, int]:
    return (k % 2) * (ATLAS - TILE), (k // 2) * (ATLAS - TILE)


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#8c9880", 0.86)
    m.albedo[..., 3] = 0.0
    m.snow[:], m.wet[:] = 0.6, 0.5
    nrng, rng = np.random.default_rng(5), random.Random("shrub_desert atlas")
    lo, mid, hi, twig = (de.srgb(c) for c in ("#6d7458", "#9ba383", "#c8cbab", "#8f7d66"))
    cov = {}
    for k in range(4):
        x0, y0 = _origin(k)
        rgb = np.empty((TILE, TILE, 3), np.float32)
        rgb[:] = mid
        alpha, ao = np.zeros((TILE, TILE), np.float32), np.ones((TILE, TILE), np.float32)
        nrm = np.zeros((TILE, TILE, 3), np.float32)
        nrm[..., 2] = 1.0
        shape = (TILE, TILE)

        def put(s, colour, shade: float, tilt: tuple[float, float]) -> None:
            if s is None:
                return
            (ys, xs), c, _ = s
            on = c > 0.4
            rgb[ys[on], xs[on]] = colour
            alpha[ys[on], xs[on]] = 1.0
            ao[ys[on], xs[on]] = shade
            nrm[ys[on], xs[on]] = (tilt[0], tilt[1], 1.0)

        # Twigs: a main stalk and side twigs off it, then narrow leaves along them, back to front.
        lines = []
        bend = rng.uniform(-0.12, 0.12)
        stalk = [(TILE * (0.5 + bend * (t / 8) ** 2), 2 + TILE * 0.86 * t / 8) for t in range(9)]
        lines.append((stalk, 3.4))
        for i in range(11):
            t = 0.10 + 0.78 * i / 10
            j = min(int(t * 8), 7)
            f = t * 8 - j
            p = (stalk[j][0] + (stalk[j + 1][0] - stalk[j][0]) * f, stalk[j][1] + (stalk[j + 1][1] - stalk[j][1]) * f)
            side = 1 if i % 2 else -1
            a = math.pi / 2 - side * math.radians(rng.uniform(20, 42))
            ln = TILE * (0.44 - 0.24 * t) * rng.uniform(0.85, 1.1)
            pts = [p]
            for _ in range(4):
                a += side * rng.uniform(-0.02, 0.13)
                pts.append((pts[-1][0] + ln / 4 * math.cos(a), pts[-1][1] + ln / 4 * math.sin(a)))
            lines.append((pts, 2.1))
        for pts, r in lines:
            for i, (p, q) in enumerate(zip(pts, pts[1:])):
                put(de.stroke(shape, p, q, r * (1 - 0.12 * i), r * (1 - 0.12 * (i + 1))), twig, 0.6, (0, 0))
        leaves = []
        for li, (pts, _) in enumerate(lines):
            for i, (p, q) in enumerate(zip(pts, pts[1:])):
                if li == 0 and i < 2:
                    continue
                axis = math.atan2(q[1] - p[1], q[0] - p[0])
                for _ in range(11):
                    f = rng.random()
                    a = axis + rng.choice((-1, 1)) * math.radians(rng.uniform(12, 62))
                    leaves.append(((p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f), a, rng.uniform(9, 17)))
        rng.shuffle(leaves)
        for i, (p, a, ln) in enumerate(leaves):
            layer = i / len(leaves)
            tone = 0.15 + 0.6 * layer + rng.uniform(-0.18, 0.2)
            c = de.mix(lo, mid, np.float32(min(tone * 2, 1))) if tone < 0.5 else \
                de.mix(mid, hi, np.float32(min(tone * 2 - 1, 1)))
            q = (p[0] + ln * math.cos(a), p[1] + ln * math.sin(a))
            wide = rng.uniform(2.0, 2.9)
            tilt = (rng.uniform(-0.45, 0.45), rng.uniform(-0.45, 0.45))
            h = ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
            put(de.stroke(shape, p, h, wide * 0.55, wide), c, 0.6 + 0.4 * layer, tilt)
            put(de.stroke(shape, h, q, wide, wide * 0.4), c * 1.04, 0.6 + 0.4 * layer, tilt)
        for e in (slice(0, 1), slice(-3, None)):  # keep every edge but the root clear, for the clamped filter
            alpha[e if e.start else slice(0, 0)] = 0.0
            alpha[:, e] = 0.0
        alpha[:, :3] = 0.0
        sl = (slice(y0, y0 + TILE), slice(x0, x0 + TILE))
        m.albedo[(*sl, slice(0, 3))] = de.bleed(rgb, alpha, 24)
        m.albedo[(*sl, 3)] = alpha
        m.normal[sl] = nrm / np.linalg.norm(nrm, axis=-1, keepdims=True) * 0.5 + 0.5
        m.ao[sl] = ao
        cov[f"tile_{k}"] = de.coverage(alpha)
    bark = (slice(None), slice(BARK[0] - 3, BARK[1] + 3))
    streak = de.noise(ATLAS, BARK[1] - BARK[0] + 6, 26, 2, nrng)
    m.albedo[(*bark, slice(0, 3))] = twig * (1 + 0.16 * streak)[..., None]
    m.albedo[(*bark, 3)] = 1.0
    m.albedo[(slice(-24, None), bark[1], slice(0, 3))] = de.mix(lo, mid, np.float32(0.6))  # the far LODs' core
    m.normal[bark] = de.normal_of(0.0012 * streak, 500.0)
    m.ao[bark] = np.linspace(0.45, 1.0, ATLAS)[:, None]
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"alphaCoverageByMip": cov}


def _branches(seed: str, count: int, length: float) -> list[dict]:
    """Branches fanning from one root crown: the outer ones low and wide, the inner ones upright."""
    rng = random.Random(f"{seed}:branches")
    out = []
    for i in range(count):
        f = (i + 0.5) / count
        az = i * 2.39996 + rng.uniform(-0.25, 0.25)
        el = math.radians(86 - 50 * f ** 0.9 + rng.uniform(-6, 6))
        ln = length * rng.uniform(0.86, 1.08) * (0.92 + 0.16 * f)
        h = Vector((math.cos(az), math.sin(az), 0))
        p = h * 0.03 * (1 + f) + Vector((0, 0, -0.08))
        pts, steps = [p.copy()], 4
        for s in range(steps):
            e = el + math.radians(16) * (s / steps - 0.3) * f
            p = p + (h * math.cos(e) + Vector((0, 0, math.sin(e)))) * (ln + 0.08) / steps
            pts.append(p.copy())
        out.append({"pts": pts, "phase": rng.random(), "rng": rng.random()})
    return out


def _wind(p: Vector, reach: float) -> float:
    return 0.0 if p.z <= 0.0 else min(1.0, (p.length / reach) ** 1.1)


def _mesh(name: str, seed: str, branches: list[dict], mat, *, sprays: int, size: float, sides: int, rows: int,
          keep: int, reach: float, core: int = 0):
    mesh = de.Mesh()
    centre = Vector((0, 0, 0.18))
    group = 1
    for bi, b in enumerate(branches):
        pts = b["pts"]
        if sides and bi % keep == 0:
            idx = range(len(pts)) if sides > 2 else (0, 2, 4)
            rings = []
            for i in idx:
                d = (pts[min(i + 1, 4)] - pts[max(i - 1, 0)]).normalized()
                e1 = d.orthogonal().normalized()
                e2, r = d.cross(e1), 0.013 * (1 - 0.17 * i)
                ring = []
                for s in range(sides + 1):
                    n = e1 * math.cos(2 * math.pi * s / sides) + e2 * math.sin(2 * math.pi * s / sides)
                    ring.append((pts[i] + n * r, ((BARK[0] + (BARK[1] - BARK[0]) * s / sides) / ATLAS, 0.02 + 0.24 * i), n,
                                 (_wind(pts[i], reach), b["phase"])))
                rings.append(ring)
            for a, c in zip(rings, rings[1:]):
                for s in range(sides):
                    mesh.face([a[s], a[s + 1], c[s + 1], c[s]], 0, group)
            group += 1
        rng = random.Random(f"{seed}:{bi}")
        for k in range(sprays):
            # Sprays start along the outer two thirds of the branch and lean off its line.
            t = (0.30 + 0.62 * (k + rng.uniform(0.1, 0.9)) / sprays) * 4
            i = min(int(t), 3)
            foot = pts[i].lerp(pts[i + 1], t - i)
            d = (pts[i + 1] - pts[i]).normalized()
            e1 = d.orthogonal().normalized()
            a = 2.4 * k + rng.uniform(0, 1.6) + 6.28 * b["rng"]
            off = e1 * math.cos(a) + d.cross(e1) * math.sin(a)
            up = (d + off * rng.uniform(0.25, 0.62) + Vector((0, 0, 0.18))).normalized()
            w = size * rng.uniform(0.85, 1.12)
            side = up.cross(off).normalized()
            face = side.cross(up)
            x0, y0 = _origin(rng.randrange(4))
            phase, flip = rng.random(), rng.choice((-1, 1))
            grid = []
            for r in range(rows + 1):
                v = r / rows
                q = foot + up * w * v + face * w * 0.16 * v * v
                line = []
                for s in (-0.5, 0.5):
                    c = q + side * w * s
                    dome = (c - centre).normalized() + Vector((0, 0, 1.0))
                    nrm = (dome.normalized() * 0.8 + face * 0.2 * (1 if face.dot(dome) >= 0 else -1)).normalized()
                    line.append((c, ((x0 + 1 + (TILE - 2) * (0.5 + s * flip)) / ATLAS, (y0 + 1 + (TILE - 2) * v) / ATLAS),
                                 nrm, (_wind(c, reach), phase)))
                grid.append(line)
            for lo, hi in zip(grid, grid[1:]):
                mesh.face([lo[0], lo[1], hi[1], hi[0]], 0, group)
            group += 1
    if core:
        # Past 150 m a card is about a pixel and its averaged alpha falls under the cutoff, so the whole
        # shrub vanished. An opaque core holds the silhouette, on a few texels so it samples the top mip.
        def at(k: int, v: float, r: float, z: float):
            a = 2 * math.pi * k / core
            p = Vector((math.cos(a) * r, math.sin(a) * r, z))
            u = (BARK[0] + BARK[1]) / 2 + 2 * math.cos(a)
            return p, (u / ATLAS, (ATLAS - 12 + 4 * v) / ATLAS), Vector((p.x, p.y, 0.45)).normalized(), (_wind(p, reach), 0.5)
        for k in range(core):
            mesh.face([at(k, 0, 0.45 * reach, 0.05), at(k + 1, 0, 0.45 * reach, 0.05), at(k + 1, 1, 0.34 * reach, 0.5 * reach),
                       at(k, 1, 0.34 * reach, 0.5 * reach)], 0, group)
            mesh.face([at(k, 1, 0.34 * reach, 0.5 * reach), at(k + 1, 1, 0.34 * reach, 0.5 * reach),
                       at(k, 1.5, 0.0, 0.62 * reach)], 0, group)
    return mesh.object(name, [mat])


def build(piece: str, out: pathlib.Path, generator: str, *, count: int, length: float, size: float) -> None:
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_leaves", materials.srgb("#8a9880"), 0.86)
    branches = _branches(piece, count, length)
    reach = length + 0.7 * size
    lods = [_mesh(f"{piece}_lod{i}", piece, branches, mat, reach=reach, **c) for i, c in enumerate((
        {"sprays": 6, "size": size, "sides": 4, "rows": 2, "keep": 1},
        {"sprays": 3, "size": size * 1.28, "sides": 3, "rows": 1, "keep": 3, "core": 7},
        {"sprays": 1, "size": size * 2.0, "sides": 0, "rows": 1, "keep": 1, "core": 5}))]
    col = de.prism(f"{piece}_collider", 0.3, 0.0, 0.35, 8)
    maps, cov = atlas()
    de.finish(piece, out, generator, lods, col, maps, SIZES, {}, {**cov, "branches": count})
