"""The swamp's sedge (refs: assets-source/refs/swamp ref-3): a rounded tussock of long arching olive
blades, dark at the root and paler to the tip than ref-3's, so it shows on the dark moss from 110 m. Scripted, no Cycles bake.

One alpha-tested slot on a 512 px atlas drawn in numpy: three tall fans of a few wide blades (170 x 440 px,
growing up from the bottom edge) under an opaque strip. The fans are strips bent along an arch, near-upright
through the middle and falling to the ground outside, over a low opaque body in every LOD. The game draws the
atlas three to four mips down (26 to 50 m), so a blade is about 24 px (3.5 cm) wide and each keeps its own tone; finer
ones merge into a lump. TEXCOORD_1 `wind`: U 0 at the ground rising to 1 at the tips, V a phase per fan."""
from __future__ import annotations

import math
import pathlib
import random

import numpy as np
from mathutils import Vector

import _desert as de
from lib import materials, scene

ATLAS, TILE, FAN_H = 512, 170, 440
STRIP = (FAN_H + 6, ATLAS - FAN_H - 6)  # (first row, rows)
SIZES = {"albedo": 512, "normal": 512, "orm": 256, "masks": 256}
ROOT, MID, TIP = (de.srgb(c) for c in ("#1f220e", "#5d5f30", "#949158"))
CARD_V = 418  # a card ends here, a mip-4 texel below the strip, which would draw dark dashes over its tips
SINK = 0.09
UP = Vector((0, 0, 1))


def _tone(t: np.ndarray, shade: float) -> np.ndarray:
    t = np.asarray(t, np.float32)
    return np.where(t[..., None] < 0.5, de.mix(ROOT, MID, de.smooth(t, 0.0, 0.5)), de.mix(MID, TIP, de.smooth(t, 0.5, 1.0))) * shade


def _fan(k: int) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """(colour, alpha, normal, ao) of one fan of blades."""
    rng, nrng = random.Random(f"swamp sedge {k}"), np.random.default_rng(90 + k)
    shape = (FAN_H, TILE)
    ys, xs = np.mgrid[0:FAN_H, 0:TILE].astype(np.float32)
    v, u = (ys + 0.5) / FAN_H, (xs + 0.5) / TILE * 2 - 1
    ragged = 0.22 * de.noise(1, TILE, 1, 12, nrng)[0]
    alpha = ((v < 0.36 * (1 + ragged[None])) & (np.abs(u) < 0.52 + 0.7 * v)).astype(np.float32)
    rgb = _tone(np.clip(v * 0.9, 0, 1), 0.8) * (1 + 0.10 * de.noise(FAN_H, TILE, 90, 5, nrng))[..., None]
    nrm = np.zeros((*shape, 3), np.float32)
    nrm[..., 2] = 1.0
    ao = np.clip(0.45 + 1.0 * v, 0, 1)
    n = 5
    order = list(range(n))
    rng.shuffle(order)
    tones = [-0.24, 0.12, -0.06, 0.20, -0.16]
    for i in order:
        x = (i + 0.5) / n * 2.2 - 1.1 + rng.uniform(-0.10, 0.10)
        reach = (0.97 - 0.22 * abs(x) ** 1.5) * rng.uniform(0.78, 1.0)
        shade, tilt, wide = 1.0 + tones[i], rng.uniform(-0.4, 0.4), rng.uniform(11.0, 13.0)
        steps, prev = 16, None
        for s in range(steps + 1):
            t = s / steps
            q = (TILE * (0.5 + 0.5 * x * (0.42 + 0.40 * t ** 0.9)), FAN_H * reach * t)
            if prev is not None:
                t0 = (s - 1) / steps
                rad = [wide * (0.75 + 0.25 * min(1, a * 4)) * (1 - max(0.0, (a - 0.45) / 0.55) ** 1.7 * 0.85) for a in (t0, t)]
                hit = de.stroke(shape, prev, q, *rad)
                if hit is not None:
                    (sy, sx), c, _ = hit
                    on = c > 0.45
                    h = sy[on] / FAN_H
                    keel = (sx[on] + 0.5 - (prev[0] + q[0]) / 2) / wide  # a folded blade: one flank lighter
                    rgb[sy[on], sx[on]] = _tone(np.clip(0.10 + 0.95 * h, 0, 1), shade) * (1 + 0.10 * np.sign(keel) * np.minimum(np.abs(keel) * 3, 1))[:, None]
                    alpha[sy[on], sx[on]] = 1.0
                    nrm[sy[on], sx[on]] = np.stack([tilt + 0.45 * np.clip(keel, -1, 1), np.full_like(keel, 0.05), np.ones_like(keel)], -1)
                    ao[sy[on], sx[on]] = np.clip(0.5 + 1.0 * h, 0, 1)
            prev = q
    alpha[-3:] = 0.0
    alpha[:, :3] = alpha[:, -3:] = 0.0
    return de.bleed(rgb, alpha, 60), alpha, nrm / np.linalg.norm(nrm, axis=-1, keepdims=True) * 0.5 + 0.5, ao


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#46602f", 0.80)
    m.albedo[..., 3] = 0.0
    m.snow[:], m.wet[:] = 0.6, 0.5
    cov = {}
    for k in range(3):
        at = (slice(0, FAN_H), slice(k * TILE, (k + 1) * TILE))
        rgb, alpha, nrm, ao = _fan(k)
        m.albedo[(*at, slice(0, 3))], m.albedo[(*at, 3)], m.normal[at], m.ao[at] = rgb, alpha, nrm, ao
        cov[f"fan_{k}"] = de.coverage(alpha[:432, :160])
    nrng = np.random.default_rng(31)
    h = STRIP[1]
    v = ((np.arange(h) + 0.5) / h)[:, None]
    streak = 0.6 * de.noise(h, ATLAS, 40, 4, nrng) + 0.6 * de.noise(h, ATLAS, 40, 10, nrng)
    streak[:, ATLAS // 2 - 24:ATLAS // 2 + 24] *= 0.4  # the far LODs' columns
    sl = slice(STRIP[0] - 6, ATLAS)
    pad = np.clip(np.arange(-6, h), 0, h - 1)
    m.albedo[sl, :, :3] = _tone(np.clip(0.08 + 0.72 * v + 0.14 * streak, 0, 1), 0.92)[pad]
    m.albedo[sl, :, 3] = 1.0
    m.normal[sl] = de.normal_of(0.0009 * streak, 400.0, wrap_x=True)[pad]
    m.ao[sl] = np.repeat(np.clip(0.45 + 0.6 * v, 0, 1), ATLAS, 1)[pad]
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"alphaCoverageByMip": cov}


# Each tier: (fans, lean at the root and at the tip in degrees, length in heights, root distance in radii, width in radii).
TOP = (11, (2, 11), (66, 108), 1.30, 0.10, 0.44)
MID_ = (15, (10, 24), (118, 150), 1.42, 0.16, 0.46)
LOW = (15, (28, 46), (130, 158), 1.12, 0.24, 0.46)


def _mesh(name: str, r: float, h: float, mat, *, body: tuple, sides: int, tiers: tuple, rows: int, far: bool):
    mesh, group = de.Mesh(), 0
    rng = random.Random("sedge_swamp")

    def wind(p: Vector) -> float:
        return 0.0 if p.z <= 0 else min(1.0, (Vector((p.x, p.y, p.z * 1.4)).length / (h * 1.5)) ** 1.4)

    def ring(k: float, j: int):
        a = 2 * math.pi * k / sides
        f, z = body[j]
        d = Vector((math.cos(a), math.sin(a), 0))
        v = j / (len(body) - 1)
        p = d * (f * r) + UP * (z * h if j else -SINK)
        u = ATLAS / 2 + 5 * math.cos(a) if far else ATLAS * (0.02 + 0.96 * k / sides)
        w = STRIP[0] + (14 + 32 * v if far else 6 + 50 * v)
        return p, (u / ATLAS, w / ATLAS), (d * (1 - 0.7 * v) + UP * 0.8).normalized(), (wind(p) * 0.5, 0.5)
    for j in range(len(body) - 1):
        for k in range(sides):
            if body[j + 1][0] == 0.0:
                mesh.face([ring(k, j), ring(k + 1, j), ring(k + 0.5, j + 1)], 0, group)
            else:
                mesh.face([ring(k, j), ring(k + 1, j), ring(k + 1, j + 1), ring(k, j + 1)], 0, group)
    for n, lean0, lean1, length, start, width in tiers:
        spin = rng.uniform(0, 6.28)
        for i in range(n):
            group += 1
            a = spin + 2 * math.pi * (i + rng.uniform(-0.25, 0.25)) / n
            out = Vector((math.cos(a), math.sin(a), 0))
            side = Vector((-out.y, out.x, 0))
            l0, l1 = math.radians(rng.uniform(*lean0)), math.radians(rng.uniform(*lean1))
            ln, w = h * length * rng.uniform(0.86, 1.10), r * width * rng.uniform(0.9, 1.1)
            tile, flip, phase = rng.randrange(3), rng.choice((-1, 1)), rng.random()
            p, line = out * (start * r) - UP * SINK, []
            for j in range(rows + 1):
                t = j / rows
                e = l0 + (l1 - l0) * t ** 1.15
                face = out * math.cos(e) - UP * math.sin(e)
                pair = []
                for s in (-0.5, 0.5):
                    q = p + side * (w * s * (0.55 + 0.45 * t))
                    dome = (q / r * 0.5 + UP).normalized()
                    pair.append((q, ((tile * TILE + 3 + (TILE - 6) * (0.5 + s * flip)) / ATLAS, (0.5 + CARD_V * t) / ATLAS),
                                 (dome * 0.85 + face * (0.15 if face.dot(dome) >= 0 else -0.15)).normalized(), (wind(q), phase)))
                line.append(pair)
                e = l0 + (l1 - l0) * (t + 0.5 / rows) ** 1.15
                p = p + (out * math.sin(e) + UP * math.cos(e)) * (ln / rows)
            for lo, hi in zip(line, line[1:]):
                mesh.face([lo[1], lo[0], hi[0], hi[1]], 0, group)
    return mesh.object(name, [mat])


def build(piece: str, out: pathlib.Path, generator: str, r: float, h: float, collider_r: float) -> None:
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_blades", materials.srgb("#46602f"), 0.80)
    lods = [_mesh(f"{piece}_lod{i}", r, h, mat, **c) for i, c in enumerate((
        {"body": ((0.50, 0.0), (0.42, 0.18), (0.0, 0.30)), "sides": 7, "tiers": (LOW, MID_, TOP), "rows": 5, "far": False},
        {"body": ((0.72, 0.0), (0.60, 0.40), (0.0, 0.74)), "sides": 6, "tiers": ((7, *LOW[1:5], 0.95), (8, *MID_[1:5], 0.85), (5, *TOP[1:5], 0.75)), "rows": 3, "far": True},
        {"body": ((0.88, 0.0), (0.74, 0.46), (0.0, 0.84)), "sides": 6, "tiers": (), "rows": 1, "far": True}))]
    col = de.prism(f"{piece}_collider", collider_r, 0.0, h, 8)
    maps, cov = atlas()
    de.finish(piece, out, generator, lods, col, maps, SIZES, {}, cov)
