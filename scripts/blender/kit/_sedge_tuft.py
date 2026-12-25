"""Olive sedge tufts for the rim where a tile's grass gives way to moss (refs: assets-source/refs/tundra
ref-1). It reuses the straw tufts' atlas layout, tone ramp and wind (`_straw_tuft`); the atlas is this
family's own, because the desert's pack is not loaded for a tundra.

What differs: the fans are narrow and radiate in tiers, steep ones over low ones, so a card the play camera
sees edge-on is one more blade and not a stick across the tuft. The blades are few, wide and of different
tones, because at 26 m the atlas is sampled about four mips down, where fine ones merge into a solid lump.
The tones are lighter than ref-1's (its tufts are about 1.3 times as bright as the moss, these 1.7 to 1.8),
because at ref-1's contrast the rim does not show from the play camera's 109 m."""
from __future__ import annotations

import math
import pathlib
import random

import numpy as np

import _desert as de
import _straw_tuft as st
from mathutils import Vector

from lib import materials, scene

BASE = "#918b59"
st.ROOT, st.MID, st.TIP = (de.srgb(c) for c in ("#4a4928", "#8e8957", "#c7bf88"))
ATLAS, FAN_H = st.ATLAS, st.FAN_H


def _fan(k: int) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """(colour, alpha, normal, ao) of one fan: a low solid foot under blades coarse enough to stay apart four mips down,
    each its own tone."""
    rng, nrng = random.Random(f"sedge fan {k}"), np.random.default_rng(60 + k)
    shape = (FAN_H, ATLAS)
    ys, xs = np.mgrid[0:FAN_H, 0:ATLAS].astype(np.float32)
    v, u = (ys + 0.5) / FAN_H, (xs + 0.5) / ATLAS * 2 - 1
    ragged = 0.13 * de.noise(1, ATLAS, 1, 26, nrng)[0] + 0.15 * de.noise(1, ATLAS, 1, 7, nrng)[0]
    top = 0.30 * np.clip(1 - np.abs(u / 0.84) ** 2.0, 0, 1) * (1 + ragged[None])
    alpha = (v < top).astype(np.float32)
    streak = de.noise(FAN_H, ATLAS, 90, 4, nrng)
    rgb = st._tone(np.clip(v * 1.10, 0, 1), 0.88) * (1 + 0.09 * streak)[..., None]
    nrm = np.zeros((*shape, 3), np.float32)
    nrm[..., 0], nrm[..., 2] = 0.22 * streak, 1.0
    ao = np.clip(0.55 + 1.1 * v, 0, 1)
    blades = []
    for _ in range(74):
        x = max(-0.70, min(0.70, rng.gauss(0, 0.33)))
        lean = 0.95 * x + rng.gauss(0, 0.17)
        reach = math.sqrt(max(0.0, 1 - (x / 0.98) ** 2)) * rng.uniform(0.50, 1.0) ** 0.8
        blades.append((x, lean, reach, rng.uniform(-0.34, 0.16), rng.uniform(0.0, 0.35)))
    blades.sort(key=lambda b: -b[2])  # tall ones at the back
    for x, lean, reach, shade, droop in blades:
        ln, a, n = FAN_H * 0.97 * reach, math.pi / 2 - lean, 7
        p = (ATLAS * (0.5 + 0.5 * x), 0.0)
        side, tilt = math.copysign(1, lean), rng.uniform(-0.35, 0.35)
        for s in range(n):
            t0, t1 = s / n, (s + 1) / n
            a -= side * droop * 1.6 / n * t1
            q = (p[0] + ln / n * math.cos(a), p[1] + ln / n * math.sin(a))
            hit = de.stroke(shape, p, q, 7.5 * (1 - 0.72 * t0), 7.5 * (1 - 0.72 * t1))
            if hit is not None:
                (sy, sx), c, _ = hit
                on = c > 0.45
                h = sy[on] / FAN_H
                rgb[sy[on], sx[on]] = st._tone(np.clip(0.25 * t1 + 0.95 * h, 0, 1), 1.0 + shade)
                alpha[sy[on], sx[on]] = 1.0
                nrm[sy[on], sx[on]] = (tilt, 0.1, 1.0)
                ao[sy[on], sx[on]] = np.clip(0.60 + 1.1 * h, 0, 1)
            p = q
    alpha[-3:] = 0.0
    alpha[:, :3] = alpha[:, -3:] = 0.0
    return de.bleed(rgb, alpha, 90), alpha, nrm / np.linalg.norm(nrm, axis=-1, keepdims=True) * 0.5 + 0.5, ao


st._fan = _fan
# Body rings (share of the radius, share of the height): low under the near fans, all there is at LOD2.
BODY = ((0.50, 0.0), (0.34, 0.20), (0.0, 0.34))
BODY_FAR = ((0.76, 0.0), (0.54, 0.42), (0.0, 0.74))
BODY_LOW = ((0.92, 0.0), (0.0, 0.88))
# Each tier of fans: (lean from upright in degrees, length as a share of the height, of the radius, root
# distance from the middle, width, all but the first two in radii). Narrow, so one seen edge-on is a blade.
LOW, STEEP, TOP = ((60, 74), 0.0, 1.04, 0.16, 1.15), ((20, 34), 1.0, 0.0, 0.14, 1.05), ((3, 13), 1.08, 0.0, 0.05, 0.95)


def _mesh(name: str, seed: str, tufts: tuple, mat, *, body: tuple, sides: int, tiers: tuple, far: bool):
    """`tufts` are (x, y, radius, height); `tiers` are (tier, fans in it) round every body."""
    mesh, group = de.Mesh(), 0
    top = max(t[3] for t in tufts)
    for ti, (cx, cy, r, h) in enumerate(tufts):
        rng = random.Random(f"{seed}:{ti}")
        c, phase, turn = Vector((cx, cy, 0)), rng.random(), rng.uniform(0, 6.28)
        wob = [rng.uniform(0.90, 1.10) for _ in range(sides)]

        def at(k: float, j: int):
            a = turn + 2 * math.pi * k / sides
            f, z = body[j]
            d = Vector((math.cos(a), math.sin(a), 0))
            v = j / (len(body) - 1)
            p = c + d * (f * r * wob[int(k) % sides]) + Vector((0, 0, z * h if j else -st.SINK))
            u = ATLAS / 2 + 5 * math.cos(a) if far else ATLAS * (0.02 + 0.96 * k / sides)
            w = st.STRIP_Y + (12 + 26 * v if far else 6 + 36 * v)
            return p, (u / ATLAS, w / ATLAS), (d * (1 - 0.8 * v) + Vector((0, 0, 0.75))).normalized(), \
                (st._wind(p.z, top), phase)

        group += 1
        for j in range(len(body) - 1):
            for k in range(sides):
                if body[j + 1][0] == 0.0:
                    mesh.face([at(k, j), at(k + 1, j), at(k + 0.5, j + 1)], 0, group)
                else:
                    mesh.face([at(k, j), at(k + 1, j), at(k + 1, j + 1), at(k, j + 1)], 0, group)
        for ((lo, hi), of_h, of_r, start, width), n in tiers:
            spin = rng.uniform(0, 2 * math.pi)
            for i in range(n):
                group += 1
                a = spin + 2 * math.pi * (i + rng.uniform(-0.22, 0.22)) / n
                out = Vector((math.cos(a), math.sin(a), 0))
                side = Vector((-out.y, out.x, 0))
                w, k = r * width * rng.uniform(0.9, 1.1), rng.uniform(0.88, 1.10)
                lean = math.radians(rng.uniform(lo, hi))
                root = c + out * (start * r) + Vector((0, 0, -st.SINK))
                up = out * math.sin(lean) + Vector((0, 0, math.cos(lean)))
                fan, flip = rng.randrange(2), rng.choice((-1, 1))
                rows = []
                for t in (0.0, 1.0):
                    line = []
                    for s in (-0.5, 0.5):
                        p = root + side * (w * s * (0.6 + 0.4 * t)) + up * ((of_h * h + of_r * r) * k * t)
                        dome = ((p - c) / r * 0.55 + Vector((0, 0, 1.0))).normalized()
                        line.append((p, ((3 + (ATLAS - 6) * (0.5 + s * flip)) / ATLAS,
                                         (fan * FAN_H + 0.5 + (FAN_H - 2) * t) / ATLAS),
                                     (dome * 0.85 + out * 0.15).normalized(), (st._wind(p.z, top), phase)))
                    rows.append(line)
                mesh.face([rows[0][1], rows[0][0], rows[1][0], rows[1][1]], 0, group)
    return mesh.object(name, [mat])


LODS = ({"body": BODY, "sides": 6, "tiers": ((LOW, 8), (STEEP, 7), (TOP, 3)), "far": False},
        {"body": BODY_FAR, "sides": 5, "tiers": ((LOW, 4),), "far": True},
        {"body": BODY_LOW, "sides": 5, "tiers": (), "far": True})


def atlas() -> tuple[de.Maps, dict]:
    """The straw's atlas with this family's fans, and a body strip painted as standing blades: fine streaks
    in the blades' own tones, so a card seen edge-on has nothing dark behind it to stand out against."""
    m, stats = st.atlas()
    sl, nrng = slice(st.STRIP_Y, ATLAS), np.random.default_rng(17)
    v = (np.arange(st.STRIP) + 0.5) / st.STRIP
    streak = 0.7 * de.noise(st.STRIP, ATLAS, 34, 3, nrng) + 0.5 * de.noise(st.STRIP, ATLAS, 40, 9, nrng)
    streak[:, ATLAS // 2 - 24:ATLAS // 2 + 24] *= 0.4  # the far LODs' columns
    tone = np.clip((0.12 + 0.84 * v)[:, None] + 0.10 * streak, 0, 1)
    m.albedo[sl, :, :3] = np.clip(st._tone(tone, 0.97), 0, 1)
    m.normal[sl] = de.normal_of(0.0006 * streak, 320.0, wrap_x=True)
    return m, stats


def build(piece: str, out: pathlib.Path, generator: str, tufts: tuple, collider_r: float) -> None:
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_blades", materials.srgb(BASE), 0.88)
    lods = [_mesh(f"{piece}_lod{i}", piece, tufts, mat, **c) for i, c in enumerate(LODS)]
    col = de.prism(f"{piece}_collider", collider_r, 0.0, max(t[3] for t in tufts), 8)
    maps, cov = atlas()
    de.finish(piece, out, generator, lods, col, maps, st.SIZES, {}, {**cov, "tufts": len(tufts)})
