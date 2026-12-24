"""The layered desert sandstones (refs: assets-source/refs/desert ref-3; how they sit on sand, ref-1).

A stone is a stack of beds. Every bed is a ring of columns round one axis: a foot set back into the
bed below, a weathered face, a shoulder and a rounded lip, then the ledge that runs in to the next
bed's foot. The plan of a bed is the soft minimum of a set of joint planes shared by the whole stone,
so its corners line up from bed to bed as in jointed rock, with clefts cut into single beds. Edges
over SHARP degrees shade hard; the worn lips and chipped shoulders are geometry.

Both sizes share one 1024 px atlas at 300 px/m, drawn in numpy (`atlas`), owned by sandstone_large:
wall bands of four thicknesses (U along the bed, V from the shaded foot to the pale worn lip), a
ledge strip (V from the shaded inner edge outward) and an open top surface."""
from __future__ import annotations

import math
import pathlib
import random
from dataclasses import dataclass

import bpy
import numpy as np
from mathutils import Vector

import _desert as de
from lib import collider, materials, scene

ATLAS, PX = 1024, 300.0
SIZES = {"albedo": 1024, "normal": 512, "orm": 512, "masks": 256}
GAP = 8
BANDS = (200, 116, 72, 72, 44)  # px tall
LEDGE = 120
SHARP = math.radians(38)


def _rows() -> tuple[list[int], int, int]:
    """(each band's first row, the ledge strip's, the top surface's)."""
    y, out = GAP, []
    for b in BANDS:
        out.append(y)
        y += b + 2 * GAP
    return out, y, y + LEDGE + 2 * GAP


ROWS, LEDGE_Y, TOP_Y = _rows()
TOP_H = ATLAS - TOP_Y - GAP


def _put(m: de.Maps, y: int, h: int, colour, height, rough, ao, pad: int = GAP) -> None:
    """Writes a U-periodic strip of h rows at row y and repeats its end rows into the gutters."""
    n = de.normal_of(height, PX, wrap_x=True)
    rows = np.clip(np.arange(-pad, h + pad), 0, h - 1)
    ys = slice(y - pad, y + h + pad)
    m.albedo[ys, :, :3], m.normal[ys] = colour[rows], n[rows]
    m.rough[ys], m.ao[ys] = rough[rows], ao[rows]


def atlas() -> tuple[de.Maps, dict]:
    m = de.Maps(ATLAS, "#cf9560", 0.86)
    m.wet[:] = 0.85
    rng, w = np.random.default_rng(77), ATLAS
    deep, body, pale, rust = (de.srgb(c) for c in ("#945532", "#d99a64", "#f0c897", "#c57d49"))

    def grain(h: int) -> np.ndarray:
        return de.noise(h * 2, w, 2.6, 2.6, rng)[:h]

    for k, (y, h) in enumerate(zip(ROWS, BANDS)):
        v = ((np.arange(h) + 0.5) / h)[:, None]
        wander = de.noise(64, w, 1, 120, rng)[0][None] * 0.05 + de.noise(64, w, 1, 22, rng)[0][None] * 0.018
        lam = np.zeros((h, w), np.float32)  # laminae: thin recessed partings that come and go along the bed
        count = max(2, round(h / 17))
        for i in range(count):
            at = (i + 0.6 + rng.uniform(-0.25, 0.25)) / count
            line = (v - at - wander * rng.uniform(0.6, 1.3)) * h
            strength = de.smooth(de.noise(64, w, 1, 46, rng)[0][None], 0.0, 1.3) * rng.uniform(0.3, 0.8)
            lam += np.exp(-(line / rng.uniform(1.0, 2.4)) ** 2) * strength
        lam = np.clip(lam, 0, 1)
        broad = de.noise(h * 2, w, 26, 70, rng)[:h]
        pits = de.smooth(de.noise(h * 2, w, 5, 11, rng)[:h], 1.8, 3.0)
        g = grain(h)
        tone = np.clip(0.42 + 0.17 * broad + 0.10 * math.sin(2.4 * k), 0, 1)
        c = de.mix(de.mix(rust, body, np.clip(tone * 2, 0, 1)), pale, np.clip(tone * 2 - 1, 0, 1) * 0.6)
        c = de.mix(c, pale, de.smooth(v + 0.03 * broad, 0.80, 1.0) * 0.55)
        c = de.mix(c, deep, np.clip(1 - de.smooth(v + 0.03 * broad, 0.0, 0.2), 0, 1) * 0.72)
        c = de.mix(c, deep, lam * 0.34 + pits * 0.18)
        c = c * (1 + 0.03 * g)[..., None]
        height = 0.005 * broad - 0.004 * lam - 0.003 * pits + 0.00018 * g
        ao = np.clip(0.45 + 0.55 * de.smooth(v, 0.0, 0.25) - 0.22 * lam, 0.2, 1) * np.ones((h, w), np.float32)
        _put(m, y, h, c, height, np.clip(0.86 + 0.03 * g + 0.05 * lam, 0, 0.94), ao)

    def surface(h: int, scale: float) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        broad, patch, g = de.noise(h * 2, w, 60, 90, rng)[:h], de.noise(h * 2, w, 16, 24, rng)[:h], grain(h)
        flake = de.noise(h * 2, w, 34, 46, rng)[:h]  # shallow flaked steps: one thin lamina ends, the next shows
        step = de.smooth(flake, 0.2, 0.75) + de.smooth(flake, 1.05, 1.6)
        rim = np.exp(-((flake - 0.45) / 0.2) ** 2) + np.exp(-((flake - 1.3) / 0.2) ** 2)
        c = de.mix(body, pale, np.clip(0.52 + 0.16 * broad + 0.10 * patch + 0.08 * step, 0, 1))
        c = de.mix(c, rust, np.clip(rim, 0, 1) * 0.2 * scale) * (1 + 0.028 * g)[..., None]
        return c, 0.004 * step * scale + 0.0025 * patch + 0.00018 * g, g

    c, hgt, g = surface(LEDGE, 0.6)
    v = (np.arange(LEDGE) + 0.5)[:, None]
    shade = np.clip(1 - de.smooth(v + 2.5 * de.noise(64, w, 1, 30, rng)[0][None], 1.0, 22.0), 0, 1)
    _put(m, LEDGE_Y, LEDGE, de.mix(c, deep, shade * 0.62), hgt, 0.88 + 0.02 * g, 1 - 0.55 * shade)
    c, hgt, g = surface(TOP_H, 1.0)
    _put(m, TOP_Y, TOP_H, c, hgt, 0.88 + 0.02 * g, np.ones((TOP_H, w), np.float32))
    m.albedo[..., :3] = np.clip(m.albedo[..., :3], 0, 1)
    return m, {"albedoLuma": round(float(m.albedo[..., :3].mean()), 3)}


@dataclass
class Bed:
    """One bed: its top (m), its size as a share of the stone's plan, its centre's shift (m), its
    atlas band, its clefts as (degrees, depth m), an optional parting (share of the bed's height,
    degrees it is centred on, half its span in degrees, depth m) that dies out along the bed, and
    its top's fall toward -x and -y (m per m)."""
    top: float
    size: float
    shift: tuple[float, float]
    band: int
    clefts: tuple[tuple[float, float], ...] = ()
    part: tuple[float, float, float, float] | None = None
    dip: tuple[float, float] = (0.0, 0.0)


def _plan(joints: list[tuple[float, float]], th: float, p: float = 22.0) -> float:
    return sum((max(math.cos(th - a), 0.0) / d) ** p for a, d in joints) ** (-1.0 / p)


FACE = 0.16  # the face starts this share of the bed above its foot


def _rings(seed: str, semi: tuple[float, float], joints: int, beds: list[Bed], bury: float, columns: int,
           wave: float, worn: float) -> list[dict]:
    """Per bed: its rings of points (foot, face, parting x3 or none, shoulder, lip), on columns all beds
    share."""
    rng = random.Random(seed)
    planes = []
    for i in range(joints):
        a = 2 * math.pi * (i + rng.uniform(-0.34, 0.34)) / joints
        planes.append((a, math.hypot(semi[0] * math.cos(a), semi[1] * math.sin(a)) * rng.uniform(0.84, 1.02)))
    # Equal angles on the ellipse, so the long sides get their share of columns.
    ths = [math.atan2(semi[1] * math.sin(t), semi[0] * math.cos(t)) for t in
           (2 * math.pi * (j + rng.uniform(-0.22, 0.22)) / columns for j in range(columns))]
    waves = [(rng.uniform(0, 6.28), rng.uniform(0, 6.28)) for _ in range(len(beds) + 1)]

    def plane_z(i: int, x: float, y: float) -> float:
        """Height of bedding plane i (the top of bed i - 1): the same surface for the beds it parts."""
        if i == 0:
            return -bury
        b, (p, q) = beds[i - 1], waves[i]
        roll = math.sin(x * 2.1 / semi[0] + p) + 0.7 * math.sin(y * 3.0 / semi[1] + q)
        return b.top + b.dip[0] * x + b.dip[1] * y + wave * roll

    out = []
    for i, bed in enumerate(beds):
        own = [(a + rng.uniform(-0.12, 0.12), d * bed.size * rng.uniform(0.92, 1.06)) for a, d in planes]
        chip = [max(0.0, rng.gauss(0, 1)) for _ in range(columns)]
        rough = [rng.uniform(-1, 1) for _ in range(columns)]
        rings: list[list[Vector]] = [[] for _ in range(7 if bed.part else 4)]
        scale = min(semi)
        for j, th in enumerate(ths):
            r = _plan(own, th) + 0.022 * scale * rough[j]
            for deg, depth in bed.clefts:
                d = abs(math.remainder(th - math.radians(deg), 2 * math.pi)) * r
                r -= depth * max(0.0, 1 - d / (0.2 * scale))
            c, sn = math.cos(th), math.sin(th)

            def at(dr: float) -> tuple[float, float]:
                return (r - dr) * c + bed.shift[0], (r - dr) * sn + bed.shift[1]

            x, y = at(0.0)
            z0, z1 = plane_z(i, x, y), plane_z(i + 1, x, y)
            h = max(z1 - z0, 0.02)
            soft = (chip[j] + chip[(j + 1) % columns] + chip[j - 1]) / 3  # a chip spans a few columns
            w = min(worn * (0.3 + 0.7 * soft + 1.1 * max(0.0, chip[j] - 0.9)), 0.42 * h)
            back = min(0.05 * scale, 0.22 * h) if i else 0.0
            lean = 0.10 * h * (0.4 + 0.6 * rough[(j * 5) % columns])
            prof = [(back, 0.0), (0.0, FACE)]
            if bed.part:
                at_, mid, half, depth = bed.part
                off = abs(math.degrees(math.remainder(th - math.radians(mid), 2 * math.pi)))
                deep = depth * max(0.0, 1 - (off / half) ** 2) if off < half else 0.0
                gap = 0.02 + 0.07 * min(2 * deep / depth, 1.0)
                prof += [(lean * at_, at_ - gap), (lean * at_ + deep, at_), (lean * at_, at_ + gap)]
            prof += [(lean, max(1 - w * 0.8 / h, 0.62)), (lean + w * 1.25, 1.0)]
            for ring, (dr, f) in zip(rings, prof):
                px, py = at(dr)
                z = plane_z(i + 1, px, py) if f == 1.0 else z0 + (z1 - z0) * f
                ring.append(Vector((px, py, z)))
        out.append({"rings": rings, "band": bed.band})
    return out


def _shell(name: str, beds: list[dict], coarse: bool, step: int, seed: str, mat) -> bpy.types.Object:
    """The stone's skin over every `step`-th column; `coarse` keeps each bed's face and lip only."""
    rng = random.Random(f"{seed}:uv")
    mesh, up = de.Mesh(), Vector((0, 0, 1))
    n = len(beds[0]["rings"][0]) // step

    def strip(a: list[Vector], b: list[Vector], arc: list[float], u0: float, va, vb) -> None:
        for j in range(n):
            jn = (j + 1) % n
            ua, ub = u0 + arc[j] * PX / ATLAS, u0 + arc[j + 1] * PX / ATLAS
            base = math.floor((ua + ub) / 2)
            ua, ub = ua - base, ub - base
            shift = max(0.0, 0.001 - ua) - max(0.0, ub - 0.999)  # the atlas clamps: slide a crossing cell inside
            ua, ub = ua + shift, ub + shift
            mesh.face([(a[j], (ua, va(j)), up), (a[jn], (ub, va(jn)), up), (b[jn], (ub, vb(jn)), up),
                       (b[j], (ua, vb(j)), up)])

    def heights(rings: list[list[Vector]]) -> list[list[float]]:
        """Each vertex's V in its band: its share of its own column's profile length, so the grain
        keeps its shape on a worn shoulder and on a square one."""
        run = [[0.0] * n]
        for a, b in zip(rings, rings[1:]):
            run.append([d + (q - p).length for d, p, q in zip(run[-1], a, b)])
        return [[d / t for d, t in zip(row, run[-1])] for row in run]

    kept = [[r[::step] for r in b["rings"]] for b in beds]
    if coarse:
        kept = [[r[0 if i else 1], r[-1]] for i, r in enumerate(kept)]
    for i, rings in enumerate(kept):
        frac = heights(rings)
        mid = rings[len(rings) // 2]
        arc = [0.0]
        for j in range(n):
            arc.append(arc[-1] + (mid[(j + 1) % n] - mid[j]).length)
        y0, h = ROWS[beds[i]["band"]], BANDS[beds[i]["band"]]
        u0 = rng.random()
        for (ka, a), (kb, b) in zip(zip(frac, rings), list(zip(frac, rings))[1:]):
            strip(a, b, arc, u0, lambda j, k=ka: (y0 + h * k[j]) / ATLAS, lambda j, k=kb: (y0 + h * k[j]) / ATLAS)
        lip = rings[-1]
        if i + 1 < len(kept):
            foot = kept[i + 1][0]
            width = [min((p - q).length * PX, LEDGE - 1) for p, q in zip(lip, foot)]
            strip(lip, foot, arc, u0, lambda j: (LEDGE_Y + width[j]) / ATLAS, lambda _: (LEDGE_Y + 0.5) / ATLAS)
            continue
        # The top: a ring part way in and a centre, mapped flat.
        c = sum(lip, Vector()) / n
        crown = 0.035 * (lip[0] - c).length
        size = max(max(abs(p.y - c.y) for p in lip) * 2 * PX, 1)
        scale = min(1.0, (TOP_H - 2) / size)

        def flat(p: Vector) -> tuple[float, float]:
            return (0.5 + (p.x - c.x) * PX * scale / ATLAS, (TOP_Y + TOP_H / 2 + (p.y - c.y) * PX * scale) / ATLAS)

        inner = [c + (p - c) * 0.62 + Vector((0, 0, crown * (0.7 + 0.5 * math.sin(1.7 * j)))) for j, p in enumerate(lip)]
        c = c + Vector((0, 0, crown))
        for j in range(n):
            jn = (j + 1) % n
            if step < 4:
                mesh.face([(q, flat(q), up) for q in (lip[j], lip[jn], inner[jn], inner[j])])
                mesh.face([(q, flat(q), up) for q in (inner[j], inner[jn], c)])
            else:
                mesh.face([(q, flat(q), up) for q in (lip[j], lip[jn], c)])
    obj = mesh.object(name, [mat])
    scene.select_only([obj])
    bpy.ops.mesh.customdata_custom_splitnormals_clear()
    obj.data.set_sharp_from_angle(angle=SHARP)
    mod = obj.modifiers.new("weighted", "WEIGHTED_NORMAL")  # flat faces stay flat, the worn edges round
    mod.keep_sharp = True
    bpy.ops.object.modifier_apply(modifier=mod.name)
    return obj


def build(piece: str, out: pathlib.Path, generator: str, *, semi: tuple[float, float], joints: int, beds: list[Bed],
          bury: float, columns: int, wave: float, worn: float, lod2_beds: tuple[int, ...]) -> None:
    """One stone: LOD0 with every ring, LOD1 on half the columns without partings, LOD2 merging the
    beds up to each one named in `lod2_beds`."""
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_rock", materials.srgb("#c98a53"), 0.86)
    rings = _rings(piece, semi, joints, beds, bury, columns, wave, worn)
    lod0 = _shell(f"{piece}_lod0", rings, False, 1, piece, mat)
    plain = [{"rings": [b["rings"][0], b["rings"][1], b["rings"][-2], b["rings"][-1]], "band": b["band"]}
             for b in rings]
    lod1 = _shell(f"{piece}_lod1", plain, False, 2, piece, mat)
    merged, first = [], 0
    for last in lod2_beds:
        merged.append({"rings": [rings[first]["rings"][0], rings[first]["rings"][1], rings[last]["rings"][-1]],
                       "band": 0})
        first = last + 1
    lod2 = _shell(f"{piece}_lod2", merged, True, 4, piece, mat)
    col = collider.collider_from(lod1, "hull", f"{piece}_collider")
    maps, stats = atlas()
    de.finish(piece, out, generator, [lod0, lod1, lod2], col, maps, SIZES, {}, {**stats, "buryM": bury})
