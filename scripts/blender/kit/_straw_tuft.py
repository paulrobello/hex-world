"""Dry straw tufts for the rim where a tile's grass thins into sand (refs: assets-source/refs/desert
ref-1). A piece is a low clump of a few tufts. Scripted, no Cycles bake.

One alpha-tested slot on a 512 px atlas drawn in numpy: two wide fans of blades (512 x 232 px, each
growing up from its bottom edge) over an opaque strip of upright straw. A tuft is a few wide fans
leaning out round three upright ones, over a low opaque core on the strip. At play distance a blade is a
fifth of a pixel wide, so the fans' dense feet and the core hold the shape still; past 150 m the core
stands taller, and at LOD2 it is all that is left. The contrast runs from dark roots to pale tips, never blade to blade, which would
flicker. TEXCOORD_1 `wind`: U 0 at the ground rising to 1 at the tips, V a phase per tuft."""
from __future__ import annotations

import math
import pathlib
import random

import numpy as np
from mathutils import Vector

import _desert as de
from lib import materials, scene

ATLAS, FAN_H, STRIP = 512, 232, 48
STRIP_Y = 2 * FAN_H
SIZES = {"albedo": 512, "normal": 512, "orm": 256, "masks": 256}
ROOT, MID, TIP = (de.srgb(c) for c in ("#8f672b", "#cc9a4a", "#f3d083"))
SINK = 0.04


def _tone(t: np.ndarray, shade: float) -> np.ndarray:
    t = np.asarray(t, np.float32)
    return np.where(t[..., None] < 0.45, de.mix(ROOT, MID, de.smooth(t, 0.0, 0.45)),
                    de.mix(MID, TIP, de.smooth(t, 0.45, 1.0))) * shade


def _fan(k: int) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """(colour, alpha, normal, ao) of one fan of blades."""
    rng, nrng = random.Random(f"straw fan {k}"), np.random.default_rng(40 + k)
    shape = (FAN_H, ATLAS)
    ys, xs = np.mgrid[0:FAN_H, 0:ATLAS].astype(np.float32)
    v, u = (ys + 0.5) / FAN_H, (xs + 0.5) / ATLAS * 2 - 1
    # The dense foot: solid under a ragged dome, so every mip keeps the fan's lower half.
    ragged = 0.10 * de.noise(1, ATLAS, 1, 40, nrng)[0] + 0.13 * de.noise(1, ATLAS, 1, 9, nrng)[0]
    top = 0.52 * np.clip(1 - np.abs(u / 0.80) ** 1.9, 0, 1) * (1 + ragged[None])
    alpha = (v < top).astype(np.float32)
    streak = de.noise(FAN_H, ATLAS, 90, 5, nrng)
    rgb = _tone(np.clip(v * 1.05, 0, 1), 0.86) * (1 + 0.07 * streak)[..., None]
    nrm = np.zeros((*shape, 3), np.float32)
    nrm[..., 0], nrm[..., 2] = 0.22 * streak, 1.0
    ao = np.clip(0.62 + 1.0 * v, 0, 1)
    blades = []
    for i in range(170):
        x = rng.gauss(0, 0.30)
        x = max(-0.66, min(0.66, x))
        lean = 0.85 * x + rng.gauss(0, 0.20)
        reach = math.sqrt(max(0.0, 1 - (x / 0.95) ** 2)) * rng.uniform(0.50, 1.0) ** 0.8
        blades.append((x, lean, reach, rng.uniform(-0.06, 0.06), rng.uniform(0.0, 0.5)))
    blades.sort(key=lambda b: -b[2])  # tall ones at the back
    for x, lean, reach, shade, droop in blades:
        ln, a, n = FAN_H * 0.97 * reach, math.pi / 2 - lean, 7
        p = (ATLAS * (0.5 + 0.5 * x), 0.0)
        side, tilt = math.copysign(1, lean), rng.uniform(-0.35, 0.35)
        for s in range(n):
            t0, t1 = s / n, (s + 1) / n
            a -= side * droop * 1.6 / n * t1
            q = (p[0] + ln / n * math.cos(a), p[1] + ln / n * math.sin(a))
            st = de.stroke(shape, p, q, 3.4 * (1 - 0.72 * t0), 3.4 * (1 - 0.72 * t1))
            if st is not None:
                (sy, sx), c, _ = st
                on = c > 0.45
                h = sy[on] / FAN_H
                rgb[sy[on], sx[on]] = _tone(np.clip(0.25 * t1 + 0.95 * h, 0, 1), 1.0 + shade)
                alpha[sy[on], sx[on]] = 1.0
                nrm[sy[on], sx[on]] = (tilt, 0.1, 1.0)
                ao[sy[on], sx[on]] = np.clip(0.65 + 1.0 * h, 0, 1)
            p = q
    alpha[-3:] = 0.0
    alpha[:, :3] = alpha[:, -3:] = 0.0
    return de.bleed(rgb, alpha, 24), alpha, nrm / np.linalg.norm(nrm, axis=-1, keepdims=True) * 0.5 + 0.5, ao


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#bd8f49", 0.88)
    m.snow[:], m.wet[:] = 0.55, 0.45
    cov = {}
    for k in range(2):
        sl = slice(k * FAN_H, (k + 1) * FAN_H)
        rgb, alpha, nrm, ao = _fan(k)
        m.albedo[sl, :, :3], m.albedo[sl, :, 3] = rgb, alpha
        m.normal[sl], m.ao[sl] = nrm, ao
        cov[f"fan_{k}"] = de.coverage(alpha)
    nrng = np.random.default_rng(7)
    sl = slice(STRIP_Y, ATLAS)
    v = (np.arange(STRIP) + 0.5) / STRIP
    streak = de.noise(STRIP, ATLAS, 40, 6, nrng)
    streak[:, ATLAS // 2 - 24:ATLAS // 2 + 24] *= 0.4  # the far LODs' columns
    tone = np.repeat((0.05 + 0.75 * v)[:, None], ATLAS, 1)
    m.albedo[sl, :, :3] = _tone(tone, 0.95) * (1 + 0.22 * streak)[..., None]
    m.normal[sl] = de.normal_of(0.0011 * streak, 320.0, wrap_x=True)
    m.ao[sl] = np.clip(0.5 + 0.7 * v, 0, 1)[:, None]
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"alphaCoverageByMip": cov}


def _wind(z: float, top: float) -> float:
    return 0.0 if z <= 0.0 else min(1.0, (z / top) ** 1.3)


def _mesh(name: str, seed: str, tufts: tuple, mat, *, sides: int, rings: int, fans: tuple[int, ...], rows: int,
          cross: int, far: bool):
    """`tufts` are (x, y, radius, height); `fans` is how many fans each carries, the first tuft first."""
    mesh, group = de.Mesh(), 0
    top = max(t[3] for t in tufts)
    for ti, (cx, cy, r, h) in enumerate(tufts):
        rng = random.Random(f"{seed}:{ti}")
        c, phase, turn = Vector((cx, cy, 0)), rng.random(), rng.uniform(0, 6.28)
        # Near, the core hides under the fans' feet; far, it stands for them.
        rows_c = ((0.74, -SINK), (0.0, 0.80 * h)) if rings == 1 else \
            ((0.72, -SINK), (0.52, 0.36 * h), (0.0, 0.62 * h)) if far else \
            ((0.50, -SINK), (0.36, 0.22 * h), (0.0, 0.42 * h))
        wob = [rng.uniform(0.86, 1.14) for _ in range(sides)]

        def at(k: int, j: int):
            a = turn + 2 * math.pi * k / sides
            f, z = rows_c[j]
            d = Vector((math.cos(a), math.sin(a), 0))
            p = c + d * (f * r * wob[k % sides]) + Vector((0, 0, z))
            v = j / (len(rows_c) - 1)
            # Far LODs sample a few columns, so their mip never reaches the clear texels beside the strip.
            uu = (ATLAS / 2 + 5 * math.cos(a)) if far else ATLAS * (0.02 + 0.96 * k / sides)
            vv = STRIP_Y + (12 + 28 * v if far else 3 + 42 * v)
            return p, (uu / ATLAS, vv / ATLAS), (d * (1 - 0.8 * v) + Vector((0, 0, 0.75))).normalized(), \
                (_wind(p.z, top), phase)

        group += 1
        for j in range(len(rows_c) - 1):
            for k in range(sides):
                if rows_c[j + 1][0] == 0.0:
                    apex = at(k, j + 1)
                    mid = apex[1] if far else (ATLAS * (0.02 + 0.96 * (k + 0.5) / sides) / ATLAS, apex[1][1])
                    mesh.face([at(k, j), at(k + 1, j), (apex[0], mid, apex[2], apex[3])], 0, group)
                else:
                    mesh.face([at(k, j), at(k + 1, j), at(k + 1, j + 1), at(k, j + 1)], 0, group)
        n = fans[min(ti, len(fans) - 1)]
        inner = min(cross, n)
        for i in range(n + inner):
            group += 1
            upright = i >= n  # through the middle, over the core
            a = turn + (2 * math.pi * (i + rng.uniform(-0.18, 0.18)) / n if not upright else
                        0.5 + 2 * math.pi * (i - n) / inner)
            out = Vector((math.cos(a), math.sin(a), 0))
            side = Vector((-out.y, out.x, 0))
            w = 2.15 * r * rng.uniform(0.92, 1.10)
            ln, lean = (h + SINK) * (rng.uniform(1.0, 1.12) if upright else rng.uniform(0.78, 0.98)), math.radians(rng.uniform(22, 36))
            if upright:
                lean = math.radians(rng.uniform(4, 16))
            fan, flip = rng.randrange(2), rng.choice((-1, 1))
            q, rows_f = c + out * (0.10 * r if upright else 0.34 * r) + Vector((0, 0, -SINK)), []
            for j in range(rows + 1):
                t = j / rows
                line = []
                for s in (-0.5, 0.5):
                    p = q + side * (w * s)
                    dome = ((p - c) / r * 0.55 + Vector((0, 0, 1.0))).normalized()
                    face = (out * math.cos(lean) - Vector((0, 0, math.sin(lean)))).normalized()
                    nrm = dome * 0.85 + face * (0.15 if face.dot(dome) >= 0 else -0.15)
                    line.append((p, ((3 + (ATLAS - 6) * (0.5 + s * flip)) / ATLAS,
                                     (fan * FAN_H + 0.5 + (FAN_H - 2) * t) / ATLAS),
                                 nrm.normalized(), (_wind(p.z, top), phase)))
                rows_f.append(line)
                e = lean * (0.7 + 0.6 * t)
                q = q + (out * math.sin(e) + Vector((0, 0, math.cos(e)))) * (ln / rows)
            for lo, hi in zip(rows_f, rows_f[1:]):
                mesh.face([lo[1], lo[0], hi[0], hi[1]], 0, group)
    return mesh.object(name, [mat])


def build(piece: str, out: pathlib.Path, generator: str, tufts: tuple, collider_r: float) -> None:
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_blades", materials.srgb("#bd8f49"), 0.88)
    lods = [_mesh(f"{piece}_lod{i}", piece, tufts, mat, **c) for i, c in enumerate((
        {"sides": 6, "rings": 2, "fans": (5, 4), "rows": 2, "cross": 3, "far": False},
        {"sides": 5, "rings": 2, "fans": (3, 1), "rows": 1, "cross": 0, "far": True},
        {"sides": 5, "rings": 1, "fans": (0,), "rows": 1, "cross": 0, "far": True}))]
    col = de.prism(f"{piece}_collider", collider_r, 0.0, max(t[3] for t in tufts), 8)
    maps, cov = atlas()
    de.finish(piece, out, generator, lods, col, maps, SIZES, {}, {**cov, "tufts": len(tufts)})
