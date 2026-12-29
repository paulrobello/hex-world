"""Water-worn granite for the water pack (refs: assets-source/refs/river, river_spring, beach, ocean; the
colours and specks are rock_small's, `_rock.granite_material`): the bank stones, the spring's granite
ring, the beach pebbles and the seabed stones. Scripted, no Cycles bake.

A master stone is a star-shaped surface, `Master.unit`: the soft minimum of an ellipsoid and a few
cleave planes, so its facets run into one another as water leaves them. It is mapped from above onto
one disc of the atlas, the disc's radius following the arc length down the side, so a stone has no
UV seam. A piece's stones are masters scaled and turned (`add`), each LOD sampling the same surface.

One 1024 px atlas, drawn in numpy at the same surface points (`atlas`), is owned by river_stones; the
other pieces ship a GLB alone and borrow it (kit-lib.mjs `sharedMapsFrom`). It holds three granite
masters, three pebbles and a seabed stone whose masks keep snow and rain off (R 0, G 0). A small patch
at its centre (`PLAIN_UV`) carries the masks of a slot that only wants the hooks: the spring's lilies.

Every stone's side runs on below its middle until its open rim is under the ground on the steepest
slope the piece stands on (`down`), so no slope shows a gap or the inside of a stone."""
from __future__ import annotations

import json
import math
import os
import pathlib
import struct
import sys
from dataclasses import dataclass

import bmesh
import bpy
import numpy as np

import _desert as de
from lib import bake, budgets, export, geom, materials, scene

ATLAS = 1024
SIZES = {"albedo": 1024, "normal": 512, "orm": 512, "masks": 256}
THETA = math.radians(125)  # the open rim, from the top
RIM = (math.sin(THETA), -math.cos(THETA))  # its share of the half width and of `down`
GUTTER = 10
PLAIN = 14  # half size (px) of the plain patch
PLAIN_UV = (0.5, 0.5)


# --- Noise at 3D points ---

def _hash(i: np.ndarray, j: np.ndarray, k: np.ndarray, seed: int) -> np.ndarray:
    h = (i * 374761393 + j * 668265263 + k * 2147483647 + seed * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 16)) * 2246822519) & 0xFFFFFFFF
    return ((h ^ (h >> 15)) & 0xFFFFFF) / float(1 << 24)


def noise3(p: np.ndarray, freq: float, seed: int, octaves: int = 1, gain: float = 0.5) -> np.ndarray:
    """Value noise of points (..., 3), about -1 to 1."""
    out, amp, total = np.zeros(p.shape[:-1]), 1.0, 0.0
    for o in range(octaves):
        q = p * freq * 2.03 ** o + 17.3 * o
        i = np.floor(q).astype(np.int64)
        f = q - i
        f = f * f * f * (f * (f * 6 - 15) + 10)
        v = 0.0
        for c in range(8):
            a, b, d = c & 1, c >> 1 & 1, c >> 2 & 1
            w = np.where(a, f[..., 0], 1 - f[..., 0]) * np.where(b, f[..., 1], 1 - f[..., 1]) * np.where(d, f[..., 2], 1 - f[..., 2])
            v = v + w * _hash(i[..., 0] + a, i[..., 1] + b, i[..., 2] + d, seed + 31 * o)
        out += amp * (2 * v - 1)
        total += amp
        amp *= gain
    return out / total * 1.6


def cells3(p: np.ndarray, freq: float, seed: int) -> np.ndarray:
    """Distance to the nearest of one jittered point a lattice cell, in cells."""
    q = p * freq
    i = np.floor(q).astype(np.int64)
    best = np.full(p.shape[:-1], 9.0)
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            for c in (-1, 0, 1):
                ix, iy, iz = i[..., 0] + a, i[..., 1] + b, i[..., 2] + c
                d = [n + _hash(ix, iy, iz, seed + 7 * k) - q[..., k] for k, n in enumerate((ix, iy, iz))]
                best = np.minimum(best, d[0] ** 2 + d[1] ** 2 + d[2] ** 2)
    return np.sqrt(best)


def grains(p: np.ndarray, freq: float, seed: int, share: float) -> np.ndarray:
    """Coverage of small round mineral grains of uneven size, about `share` of the lattice's cells holding one."""
    q = p * freq
    i = np.floor(q).astype(np.int64)
    out = np.zeros(p.shape[:-1])
    for c in range(27):
        k = [i[..., a] + c // 3 ** a % 3 - 1 for a in range(3)]
        d = np.sqrt(sum((n + _hash(*k, seed + 7 * a) - q[..., a]) ** 2 for a, n in enumerate(k)))
        size = 0.62 * (1 - _hash(*k, seed + 40) / share)  # below 0: no grain in this cell
        out = np.maximum(out, np.clip((size - d) / 0.16 + 0.5, 0, 1) * (size > 0.12))
    return out


def perlin(p: np.ndarray, scale: float, detail: int, seed: int) -> np.ndarray:
    """Blender's noise texture (Fac, normalized fBM, roughness 0.5) at points p, on this module's lattice."""
    out, amp, total = np.zeros(p.shape[:-1]), 1.0, 0.0
    for o in range(detail + 1):
        q = p * scale * 2.0 ** o + 17.3 * o
        i = np.floor(q).astype(np.int64)
        f = q - i
        w = f * f * f * (f * (f * 6 - 15) + 10)
        for c in range(8):
            k = [c >> a & 1 for a in range(3)]
            h = (_hash(*(i[..., a] + k[a] for a in range(3)), seed + 31 * o) * 12).astype(np.int64)
            g = _EDGES[np.minimum(h, 11)]
            dot = sum(g[..., a] * (f[..., a] - k[a]) for a in range(3))
            out += amp * dot * np.prod([w[..., a] if k[a] else 1 - w[..., a] for a in range(3)], axis=0)
        total += amp
        amp *= 0.5
    return 0.5 + 0.5 * 0.982 * out / total


_EDGES = np.array([(a, b, 0) for a in (1, -1) for b in (1, -1)] + [(a, 0, b) for a in (1, -1) for b in (1, -1)]
                  + [(0, a, b) for a in (1, -1) for b in (1, -1)], float)


def ramp(x: np.ndarray, a: float, b: float) -> np.ndarray:
    """0 at a, 1 at b, linear and clamped (Blender's Map Range)."""
    return np.clip((x - a) / (b - a), 0, 1)


# --- Masters ---

@dataclass(frozen=True)
class Master:
    """`cell`: its square in the atlas (x, y, px). `semi`: the half sizes (m) it is painted at (x, y, up,
    down), `side` the painted half size down where stones run deeper than the shape's own (their grain
    would stretch). `planes` cleave it at `keep` of its reach; `round_` is the soft minimum's power, lower rounder."""
    cell: tuple[int, int, int]
    seed: int
    semi: tuple[float, float, float, float]
    kind: str
    planes: int = 9
    keep: tuple[float, float] = (0.74, 0.92)
    round_: float = 13.0
    side: float = 0.0

    def _planes(self) -> list[tuple[np.ndarray, float]]:
        rng = np.random.default_rng(self.seed)
        out = []
        for i in range(self.planes):
            a = 2 * math.pi * (i + rng.uniform(-0.3, 0.3)) / self.planes
            el = rng.uniform(0.1, 0.7) if i % 3 else rng.uniform(0.85, 1.3)
            out.append((np.array([math.cos(a) * math.cos(el), math.sin(a) * math.cos(el), math.sin(el)]), rng.uniform(*self.keep)))
        return out

    def _raw(self, d: np.ndarray) -> np.ndarray:
        s = np.ones(d.shape[:-1])
        for n, keep in self._planes():
            s += (np.maximum(d @ n, 0) / keep) ** self.round_
        r = s ** (-1 / self.round_)
        return d * (r * (1 + 0.05 * noise3(d, 1.3, self.seed + 5)))[..., None]

    def unit(self, theta: np.ndarray, phi: np.ndarray) -> np.ndarray:
        """The surface at polar angle theta from the top, scaled to reach 1 sideways and up."""
        d = np.stack([np.sin(theta) * np.cos(phi), np.sin(theta) * np.sin(phi), np.cos(theta)], -1)
        return self._raw(d) / _extent(self)

    def _arc(self, painted: bool) -> tuple[np.ndarray, np.ndarray]:
        """Polar angles and the radius of each on a disc (1 at the rim), by arc length down the side. On
        the painted disc a deep `side` is measured, counting less and less toward the buried rim."""
        t = np.linspace(0, math.pi, 721)
        a, b, up, down = self.semi
        x, z = np.sin(t) * (a + b) / 2, np.cos(t) * np.where(t < math.pi / 2, up, (painted and self.side) or down)
        weight = 1 - 0.85 * de.smooth(t[1:], math.pi / 2, THETA) if painted and self.side else 1.0
        s = np.concatenate([[0], np.cumsum(np.hypot(np.diff(x), np.diff(z)) * weight)])
        return t, s / np.interp(THETA, t, s)

    def theta(self, rho: np.ndarray, painted: bool = False) -> np.ndarray:
        """Polar angle at disc radius rho, of the mesh's rings or of the `painted` disc."""
        t, r = self._arc(painted)
        return np.interp(rho, r, t)

    def disc(self, rho: np.ndarray) -> np.ndarray:
        """The painted disc's radius at a mesh ring's rho."""
        if not self.side:
            return rho
        t, r = self._arc(True)
        return np.interp(self.theta(rho), t, r)

    def uv(self, rho: np.ndarray, phi: np.ndarray) -> np.ndarray:
        x, y, px = self.cell
        r = (px / 2 - GUTTER) * rho
        return np.stack([x + px / 2 + r * np.cos(phi), y + px / 2 + r * np.sin(phi)], -1) / ATLAS


_EXTENT: dict[Master, np.ndarray] = {}


def _extent(m: Master) -> np.ndarray:
    if m not in _EXTENT:
        t, p = np.meshgrid(np.linspace(0, THETA, 90), np.linspace(0, 2 * math.pi, 180))
        q = m._raw(np.stack([np.sin(t) * np.cos(p), np.sin(t) * np.sin(p), np.cos(t)], -1))
        _EXTENT[m] = np.array([np.abs(q[..., 0]).max(), np.abs(q[..., 1]).max(), q[..., 2].max()])
    return _EXTENT[m]


SIDE = 0.9  # the bank stones run 0.56 to 1.27 m down; deeper would cost the tops their texels
GRANITE = (Master((0, 0, 512), 11, (0.52, 0.42, 0.30, 0.34), "granite", side=SIDE),
           Master((512, 0, 512), 23, (0.52, 0.42, 0.30, 0.34), "granite", planes=8, side=SIDE),
           Master((0, 512, 512), 38, (0.52, 0.42, 0.30, 0.34), "granite", planes=10, side=SIDE))
PEBBLE = (Master((512, 512, 256), 41, (0.15, 0.12, 0.09, 0.2), "warm", planes=6, keep=(0.82, 0.96), round_=9),
          Master((768, 512, 256), 52, (0.15, 0.12, 0.09, 0.2), "slate", planes=6, keep=(0.82, 0.96), round_=9),
          Master((512, 768, 256), 63, (0.15, 0.12, 0.09, 0.2), "pale", planes=6, keep=(0.82, 0.96), round_=9))
SEABED = Master((768, 768, 256), 74, (0.4, 0.32, 0.07, 0.07), "seabed", planes=9)


# --- The atlas ---

MOSS_CUT = (0.52, 0.68)
GRAIN = 0.75  # the bank stones are 0.7 of the painted size, the spring's 1.1: sizes true between them

def _granite(p: np.ndarray, s: int) -> np.ndarray:
    """rock_small's granite (`_rock.granite_material`'s scales and colours) at points p (m). Its bake averages
    the specks over 3 to 4 mm texels, so they are drawn fainter here; the clouding is a little stronger."""
    c, p = de.srgb, p * GRAIN
    col = de.mix(c("#817e77"), c("#aba79e"), ramp(perlin(p, 3.0, 4, s), 0.38, 0.62))
    speck = perlin(p, 85.0, 1, s + 1)
    col = de.mix(col, c("#3b3936"), 0.55 * ramp(speck, 0.37, 0.29))
    col = de.mix(col, c("#c4bfb3"), 0.8 * ramp(speck, 0.63, 0.71))
    streak = perlin(p * np.array([1, 1, 0.25]), 6.0, 6, s + 2)
    return de.mix(col, c("#5d5a54"), 0.95 * ramp(streak, 0.44, 0.68))


def _paint(m: Master, q: np.ndarray, p: np.ndarray, up: np.ndarray) -> tuple:
    """(sRGB, relief m, roughness) at unit points q, painted points p (m) and normal z `up`."""
    c, s = de.srgb, 100 * m.seed
    broad, fine = noise3(p, 14.0, s + 3, 4), noise3(p, 60.0, s + 4, 2)
    pits = de.smooth(-noise3(p, 34.0, s + 6, 2), 0.45, 0.95)
    if m.kind == "granite":
        col = _granite(p, s)
        relief = 0.004 * noise3(p, 9.0, s + 3, 2) + 0.0006 * fine  # worn: near the flat bump of the land rocks
        # Soft moss on the upper faces, sparser than the rocks on land, clear of the foot the water washes.
        n = perlin(p, 5.0, 3, s + 9)
        moss = ramp(up, 0.45, 0.85) * ramp(n, *MOSS_CUT) * de.smooth(q[..., 2], 0.15, 0.45)
        col = de.mix(col, de.mix(c("#4a6224"), c("#6f8434"), ramp(n, 0.5, 0.7)), 0.75 * moss)
        relief += 0.002 * moss
        rough = 0.72 + 0.05 * fine + 0.2 * moss
    elif m.kind == "seabed":
        col = _granite(p, s)
        algae = de.smooth(noise3(p, 8.0, s + 9, 3), -0.3, 0.6)
        col = de.mix(col, c("#6c7059"), 0.55 * algae)
        relief = 0.0035 * noise3(p, 9.0, s + 3, 2) + 0.0006 * fine
        rough = 0.62 + 0.05 * fine
    else:
        lo, hi = {"warm": ("#7d7163", "#a3937f"), "slate": ("#5c5d5e", "#7b7b79"), "pale": ("#a39c90", "#c6bfb2")}[m.kind]
        col = de.mix(c(lo), c(hi), de.smooth(noise3(p, 16.0, s, 3), -0.6, 0.6))
        col = de.mix(col, c("#d6d0c4"), 0.28 * grains(p, 190.0, s + 1, 0.4))
        col = de.mix(col, c("#3f3b36"), 0.3 * grains(p, 170.0, s + 60, 0.35))
        if m.kind == "slate":  # a quartz vein across the pebble
            band = np.abs(p @ np.array([0.62, 0.35, 0.7]) - 0.02 + 0.006 * broad)
            col = de.mix(col, c("#c9c3b6"), 0.7 * (1 - de.smooth(band, 0.002, 0.0055)))
        relief = 0.0016 * broad + 0.0004 * fine - 0.0006 * pits
        rough = 0.6 + 0.05 * fine
    if m.kind != "granite" and m.kind != "seabed":
        col = col * (1 - 0.22 * pits)[..., None]
    return col, relief, rough


def atlas() -> tuple[de.Maps, dict]:
    maps = de.Maps(ATLAS, "#8b8a84", 0.7)
    means = {}
    for m in (*GRANITE, *PEBBLE, SEABED):
        x0, y0, px = m.cell
        ys, xs = np.mgrid[0:px, 0:px] + 0.5 - px / 2
        rad = px / 2 - GUTTER
        k = np.minimum(1.0, 1.04 * rad / np.maximum(np.hypot(xs, ys), 1e-6))  # the gutter repeats the rim
        a, b, up, down = m.semi

        def at(dx: float, dy: float) -> tuple[np.ndarray, np.ndarray]:
            x, y = xs * k + dx, ys * k + dy
            q = m.unit(m.theta(np.hypot(x, y) / rad, True), np.arctan2(y, x))
            return q, q * np.stack(np.broadcast_arrays(a, b, np.where(q[..., 2] > 0, up, m.side or down)), -1)

        q, p = at(0, 0)
        pu, pv = at(0.5, 0)[1] - at(-0.5, 0)[1], at(0, 0.5)[1] - at(0, -0.5)[1]
        n = np.cross(pu, pv)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        col, relief, rough = _paint(m, q, p, n[..., 2])
        hv, hu = np.gradient(relief)
        fine = np.cross(pu + n * hu[..., None], pv + n * hv[..., None])
        fine /= np.linalg.norm(fine, axis=-1, keepdims=True)
        t = pu - n * (pu * n).sum(-1, keepdims=True)
        t /= np.linalg.norm(t, axis=-1, keepdims=True)
        tang = np.stack([(fine * t).sum(-1), (fine * np.cross(n, t)).sum(-1), (fine * n).sum(-1)], -1)
        # The foot: damp and shaded where the stone meets the ground, about its middle.
        foot = 1 - de.smooth(q[..., 2] + 0.08 * noise3(p, 12.0, m.seed, 2), -0.35, 0.2)
        if m.kind not in ("seabed", "granite"):  # granite's damp foot is COLOR_0 (`damp`)
            col = de.mix(col, col * np.array([0.62, 0.58, 0.52]), 0.8 * foot)
            rough = rough - 0.16 * foot
        box = (slice(y0, y0 + px), slice(x0, x0 + px))
        maps.albedo[box][..., :3] = np.clip(col, 0, 1)
        maps.normal[box] = tang * 0.5 + 0.5
        maps.rough[box] = np.clip(rough, 0.35, 0.95)
        maps.ao[box] = (1 - 0.5 * foot) * (1 - 0.12 * np.clip(-relief / 0.006, 0, 1))
        maps.snow[box] = 0.0 if m.kind == "seabed" else 1.0
        maps.wet[box] = 0.0 if m.kind == "seabed" else 0.6
        seen = (np.hypot(xs, ys) < rad) & (q[..., 2] > 0.1)
        lin = np.where(col <= 0.04045, col / 12.92, ((np.maximum(col, 0) + 0.055) / 1.055) ** 2.4)
        means[f"{m.kind}{m.seed}"] = [round(float(v), 4) for v in lin[seen].mean(0)]
    mid = slice(ATLAS // 2 - PLAIN, ATLAS // 2 + PLAIN)
    maps.snow[mid, mid], maps.wet[mid, mid], maps.ao[mid, mid] = 1.0, 0.8, 1.0
    return maps, {"albedoMeanLinear": means}


# --- Meshes ---

def down(zc: float, drop: float) -> float:
    """The half size below a stone's middle (height zc) that puts its open rim at -drop."""
    return (zc + drop) / RIM[1]


def add(mesh: de.Mesh, m: Master, at: tuple, semi: tuple, yaw: float, rings: int, segs: int, group: int, mat: int = 0) -> None:
    """Master m with its middle `at`, half sizes `semi` (x, y, up, down) and `yaw`: `rings` rings of `segs`."""
    size = np.array(semi[:3])
    c, s = math.cos(yaw), math.sin(yaw)

    def surface(rho: np.ndarray, phi: np.ndarray) -> np.ndarray:
        q = m.unit(m.theta(rho), phi)
        q = q * np.where(q[..., 2:] > 0, size, np.array([*semi[:2], semi[3]]))
        return np.stack([c * q[..., 0] - s * q[..., 1], s * q[..., 0] + c * q[..., 1], q[..., 2]], -1) + np.array(at)

    def corners(rho: np.ndarray, phi: np.ndarray) -> list:
        r = np.maximum(rho, 1e-3)
        n = np.cross(surface(r + 5e-4, phi) - surface(r - 5e-4, phi), surface(r, phi + 1e-3) - surface(r, phi - 1e-3))
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        return [(tuple(map(float, p)), tuple(map(float, u)), tuple(map(float, k)))
                for p, u, k in zip(surface(rho, phi), m.uv(m.disc(rho), phi), n)]

    grid = [corners(np.full(segs, (i + 1) / rings), 2 * math.pi * (np.arange(segs) + 0.5 * (i % 2)) / segs) for i in range(rings)]
    top = corners(np.zeros(1), np.zeros(1))[0]
    for k in range(segs):
        j = (k + 1) % segs
        mesh.face([top, grid[0][k], grid[0][j]], mat, group)
        for i in range(rings - 1):
            a, b = grid[i], grid[i + 1]
            if i % 2 == 0:  # the lower ring is half a step on
                mesh.face([a[k], b[k], a[j]], mat, group)
                mesh.face([a[j], b[k], b[j]], mat, group)
            else:
                mesh.face([a[k], b[k], b[j]], mat, group)
                mesh.face([a[k], b[j], a[j]], mat, group)


# --- Export ---

def damp(p: np.ndarray, edge: float) -> np.ndarray:
    """COLOR_0 at Blender points p: damp below about height `edge`, dry a hand's breadth above."""
    wave = 0.03 * np.sin(5.1 * p[:, 0] + 2.0) * np.sin(4.3 * p[:, 1])
    dry = de.smooth(p[:, 2], edge + wave - 0.06, edge + wave + 0.08)[:, None]
    return np.concatenate([np.array([0.46, 0.44, 0.40]) * (1 - dry) + dry, np.ones_like(dry)], 1)

def density(obj: bpy.types.Object, plain: tuple) -> dict:
    """Texel density per slot, without the `plain` slots (listed last), whose UVs are one point."""
    o = obj.copy()
    o.data = obj.data.copy()
    scene.link(o)
    names = [m.name for m in o.data.materials]
    keep = [n for n in names if n not in plain]
    assert names[:len(keep)] == keep, names
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index >= len(keep)], context="FACES")
    bm.to_mesh(o.data)
    bm.free()
    while len(o.data.materials) > len(keep):
        o.data.materials.pop()
    out = de.slot_density(o, ATLAS)
    bpy.data.objects.remove(o, do_unlink=True)
    return out


def finish(piece: str, generator: str, lods: list, col: bpy.types.Object, collider: str, stats: dict,
           colour=None, plain: tuple = ()) -> None:
    """Budget and density checks, the atlas, GLB and reports. `colour` maps (n, 3) Blender points to
    COLOR_0 per slot; the slots in `plain` sample only the plain patch."""
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    maps, painted = atlas()
    tris = tuple(geom.tri_count(o) for o in lods)
    texel = density(lods[0], plain)
    vs = np.array([v.co for v in lods[0].data.vertices])
    ground = max(math.hypot(v.co.x, v.co.y) for v in col.data.vertices)
    shape = {"min": vs.min(0).round(3).tolist(), "max": vs.max(0).round(3).tolist(),
             "reach": round(float(np.hypot(vs[:, 0], vs[:, 1]).max()), 3), "colliderReach": round(ground, 3)}
    print(f"{piece}: tris per LOD {tris}, texel {texel}, shape {shape}, {stats}")
    budgets.check(tris, "prop", piece)
    assert all(t["median"] >= 256 for t in texel.values()), texel
    col.name = col.data.name = f"{piece}_collider"
    col["collider"] = collider
    maps.write(piece, out, SIZES)
    root = scene.empty(piece)
    for o in [*lods, col]:
        o.parent = root
    glb = str(out / f"{piece}.glb")
    export.export_glb(root, glb)
    if colour:
        add_color0(glb, colour)
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(
        str(out / "bake-report.json"), receiverSignature=maps.signature(),
        device="none (numpy-drawn atlas, no Cycles bake)", samples=0, marginPx=GUTTER,
        channels={c: {"size": s, "colorspace": "srgb" if c == "albedo" else "linear"} for c, s in SIZES.items()},
        texelDensityPxPerM=texel, bakeStats={**painted, **stats}, shape=shape, lod2Drops={},
        skipped=os.environ.get("HEXW_SKIP_BAKE") == "1")


def add_color0(path: str, colour: dict) -> None:
    """Appends COLOR_0 (FLOAT VEC4) to the LOD primitives of the slots in `colour`, as
    `_desert_ground.add_color0` does, from each vertex's height too."""
    data = pathlib.Path(path).read_bytes()
    jlen = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + jlen])
    blob = bytearray(data[28 + jlen:28 + jlen + struct.unpack_from("<I", data, 20 + jlen)[0]])
    acc, views = j["accessors"], j["bufferViews"]
    for mesh in j["meshes"]:
        for prim in mesh["primitives"] if "_lod" in mesh.get("name", "") else ():
            slot = j["materials"][prim["material"]]["name"]
            if slot not in colour:
                continue
            a = acc[prim["attributes"]["POSITION"]]
            v = views[a["bufferView"]]
            assert v.get("byteStride", 12) == 12 and a["componentType"] == 5126
            start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
            p = np.frombuffer(bytes(blob[start:start + 12 * a["count"]]), "<f4").reshape(-1, 3).astype(float)
            vals = np.round(np.clip(colour[slot](np.stack([p[:, 0], -p[:, 2], p[:, 1]], -1)), 0, 1), 5).astype("<f4").tobytes()
            blob += b"\0" * (-len(blob) % 4)
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(vals), "target": 34962})
            blob += vals
            acc.append({"bufferView": len(views) - 1, "componentType": 5126, "count": a["count"], "type": "VEC4"})
            prim["attributes"]["COLOR_0"] = len(acc) - 1
    blob += b"\0" * (-len(blob) % 4)
    j["buffers"] = [{"byteLength": len(blob)}]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    pathlib.Path(path).write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(js) + len(blob))
                                   + struct.pack("<II", len(js), 0x4E4F534A) + js
                                   + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob))


def lod_object(piece: str, lod: int, mesh: de.Mesh, slots: list[str]) -> bpy.types.Object:
    mats = [bpy.data.materials.get(s) or materials.pbr_material(s, materials.srgb("#8b8a84"), 0.7) for s in slots]
    return mesh.object(f"{piece}_lod{lod}", mats)
