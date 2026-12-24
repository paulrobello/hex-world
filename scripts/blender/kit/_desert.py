"""Shared code of the desert scatter props (refs: assets-source/refs/desert ref-3): the mesh collector,
the periodic noise and line painters of the numpy atlases, and the export and reports.

The cacti share one atlas and the sandstones another (`_cactus.atlas`, `_sandstone.atlas`), drawn in
numpy at metric scale, so nothing is baked in Cycles. A shared atlas belongs to one piece; its
siblings ship a GLB alone and borrow the whole map set (kit-lib.mjs `sharedMapsFrom`), so the report's
`receiverSignature` is the atlas's own hash, the same for every piece that samples it."""
from __future__ import annotations

import hashlib
import math
import os
import pathlib

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from lib import bake, budgets, export, geom, scene, uv

WIND_UV = "wind"
Corner = tuple  # (position, uv, normal[, wind uv])


def srgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255


# --- Mesh collector ---

class Mesh:
    """Triangles and quads with explicit corner UVs and normals; vertices weld by position within a
    `group`, so cards never share vertices with the surface they stand on."""

    def __init__(self) -> None:
        self.verts: list[tuple] = []
        self.index: dict = {}
        self.faces: list[tuple[list[int], int]] = []
        self.loops: list[Corner] = []

    def vert(self, p: Vector, group: int) -> int:
        k = (group, round(p[0], 5), round(p[1], 5), round(p[2], 5))
        if k not in self.index:
            self.index[k] = len(self.verts)
            self.verts.append((p[0], p[1], p[2]))
        return self.index[k]

    def face(self, corners: list[Corner], mat: int = 0, group: int = 0) -> None:
        """A triangle or a quad (split along its 0-2 diagonal), counter-clockwise from outside."""
        for tri in ([0, 1, 2],) if len(corners) == 3 else ([0, 1, 2], [0, 2, 3]):
            c = [corners[i] for i in tri]
            ids = [self.vert(x[0], group) for x in c]
            if len(set(ids)) < 3:
                continue
            self.faces.append((ids, mat))
            self.loops += c

    def object(self, name: str, mats: list[bpy.types.Material]) -> bpy.types.Object:
        me = bpy.data.meshes.new(name)
        me.from_pydata(self.verts, [], [f for f, _ in self.faces])
        assert len(me.polygons) == len(self.faces), name
        for m in mats:
            me.materials.append(m)
        uvl = me.uv_layers.new(name="UVMap")
        wind = me.uv_layers.new(name=WIND_UV) if len(self.loops[0]) > 3 else None
        me.uv_layers.active = uvl
        normals = []
        for poly, (_, mat) in zip(me.polygons, self.faces):
            poly.use_smooth = True
            poly.material_index = mat
            for li in poly.loop_indices:
                c = self.loops[li]
                uvl.data[li].uv = c[1]
                normals.append(Vector(c[2]).normalized())
                if wind:
                    wind.data[li].uv = c[3]
        me.normals_split_custom_set(normals)
        me.update()
        return scene.link(bpy.data.objects.new(name, me))


def prism(name: str, r: float, z0: float, z1: float, sides: int = 10) -> bpy.types.Object:
    """A round collider prism (its corners at reach r)."""
    bm = bmesh.new()
    for z in (z0, z1):
        for k in range(sides):
            a = 2 * math.pi * (k + 0.5) / sides
            bm.verts.new((r * math.cos(a), r * math.sin(a), z))
    bmesh.ops.convex_hull(bm, input=bm.verts)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    return scene.link(bpy.data.objects.new(name, me))


# --- Numpy painting (Blender pixel order: row 0 = v 0) ---

def noise(h: int, w: int, ly: float, lx: float, rng: np.random.Generator) -> np.ndarray:
    """Band-limited noise with correlation lengths (ly, lx) px, periodic on both axes, std 1."""
    f = np.fft.rfft2(rng.standard_normal((h, w)))
    fy, fx = np.fft.fftfreq(h)[:, None] * ly, np.fft.rfftfreq(w)[None] * lx
    n = np.fft.irfft2(f * np.exp(-2.0 * math.pi * (fx ** 2 + fy ** 2)), s=(h, w))
    return ((n - n.mean()) / (n.std() + 1e-9)).astype(np.float32)


def smooth(x: np.ndarray, a: float, b: float) -> np.ndarray:
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a: np.ndarray, b: np.ndarray, t: np.ndarray) -> np.ndarray:
    return a + (b - a) * np.asarray(t)[..., None]


def stroke(shape: tuple[int, int], p: tuple, q: tuple, r0: float, r1: float, wrap: bool = False):
    """Soft coverage of a tapered line from p to q ((x, y) px, radii r0 to r1 px): (window, coverage,
    t along it). The window is index arrays, wrapped on y when `wrap`."""
    pad = max(r0, r1) + 1.5
    x0, x1 = int(max(0, min(p[0], q[0]) - pad)), int(min(shape[1], max(p[0], q[0]) + pad + 1))
    y0, y1 = int(math.floor(min(p[1], q[1]) - pad)), int(max(p[1], q[1]) + pad + 1)
    if not wrap:
        y0, y1 = max(0, y0), min(shape[0], y1)
    if x0 >= x1 or y0 >= y1:
        return None
    ys, xs = np.mgrid[y0:y1, x0:x1]
    dx, dy = q[0] - p[0], q[1] - p[1]
    t = np.clip(((xs + 0.5 - p[0]) * dx + (ys + 0.5 - p[1]) * dy) / max(dx * dx + dy * dy, 1e-6), 0, 1)
    d = np.hypot(xs + 0.5 - p[0] - t * dx, ys + 0.5 - p[1] - t * dy)
    cov = np.clip(r0 + (r1 - r0) * t - d + 0.5, 0, 1).astype(np.float32)
    return (ys % shape[0], xs), cov, t


def normal_of(height: np.ndarray, px_per_m: float, wrap_x: bool = False, wrap_y: bool = False) -> np.ndarray:
    """Tangent-space normal (encoded RGB) of a height field in metres; an axis that wraps in the
    atlas differentiates across its wrap."""
    def grad(axis: int, wrap: bool) -> np.ndarray:
        if wrap:
            return (np.roll(height, -1, axis) - np.roll(height, 1, axis)) * 0.5 * px_per_m
        return np.gradient(height, axis=axis) * px_per_m
    n = np.stack([-grad(1, wrap_x), -grad(0, wrap_y), np.ones_like(height)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5


def shrink(a: np.ndarray, size: int, normal: bool = False) -> np.ndarray:
    f = a.shape[0] // size
    b = a.reshape(size, f, size, f, -1).mean(axis=(1, 3))
    if normal:
        v = b[..., :3] * 2 - 1
        b[..., :3] = v / np.linalg.norm(v, axis=-1, keepdims=True) * 0.5 + 0.5
    return b


def bleed(rgb: np.ndarray, alpha: np.ndarray, steps: int) -> np.ndarray:
    """Spreads opaque colour into the transparent texels, so filtered card edges keep their colour."""
    c, on = rgb * (alpha[..., None] > 0.5), (alpha > 0.5).astype(np.float32)
    for _ in range(steps):
        s, w = np.zeros_like(c), np.zeros_like(on)
        for ax, d in ((0, 1), (0, -1), (1, 1), (1, -1)):
            s += np.roll(c, d, ax)
            w += np.roll(on, d, ax)
        grow = (on == 0) & (w > 0)
        c[grow], on[grow] = s[grow] / w[grow][:, None], 1.0
    return np.where(on[..., None] > 0, c, rgb)


def coverage(alpha: np.ndarray) -> list[float]:
    """Share of texels over the 0.5 cutoff at each box-filtered mip."""
    out, a = [], alpha.astype(np.float32)
    while True:
        out.append(round(float((a >= 0.5).mean()), 3))
        if min(a.shape) < 8:
            return out
        a = a[: a.shape[0] // 2 * 2, : a.shape[1] // 2 * 2]
        a = a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2).mean(axis=(1, 3))


class Maps:
    """An atlas's arrays: albedo (sRGB RGB, A), encoded normal RGB, roughness, ao, masks R and G."""

    def __init__(self, size: int, base: str, rough: float) -> None:
        self.size = size
        self.albedo = np.ones((size, size, 4), np.float32)
        self.albedo[..., :3] = srgb(base)
        self.normal = np.empty((size, size, 3), np.float32)
        self.normal[:] = (0.5, 0.5, 1.0)
        self.rough = np.full((size, size), rough, np.float32)
        self.ao = np.ones((size, size), np.float32)
        self.snow = np.ones((size, size), np.float32)
        self.wet = np.full((size, size), 0.4, np.float32)

    def signature(self) -> str:
        h = hashlib.sha256()
        for a in (self.albedo, self.normal, self.rough, self.ao, self.snow, self.wet):
            h.update(np.round(np.clip(a, 0, 1) * 255).astype(np.uint8).tobytes())
        return h.hexdigest()

    def write(self, piece: str, out: pathlib.Path, sizes: dict[str, int]) -> None:
        one = np.ones((self.size, self.size), np.float32)
        maps = {"albedo": np.clip(self.albedo, 0, 1),
                "normal": np.concatenate([self.normal, one[..., None]], -1),
                "orm": np.stack([self.ao, self.rough, 0 * one, one], -1),
                "masks": np.stack([self.snow, self.wet, 0 * one, one], -1)}
        for ch, a in maps.items():
            s = sizes[ch]
            if s != self.size:
                a = shrink(a, s, normal=ch == "normal")
            bake.write_png(s, a.reshape(-1, 4).astype(np.float32), str(out / f"{piece}.{ch}.png"),
                           non_color=ch != "albedo")


# --- Export ---

def slot_density(obj: bpy.types.Object, atlas: int) -> dict:
    """Texel density per material slot of obj."""
    out = {}
    for i, m in enumerate(obj.data.materials):
        o = obj.copy()
        o.data = obj.data.copy()
        scene.link(o)
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index != i], context="FACES")
        bm.to_mesh(o.data)
        bm.free()
        out[m.name] = {k: round(v, 1) for k, v in uv.measure_texel_density(o, atlas).items()}
        bpy.data.objects.remove(o, do_unlink=True)
    bpy.context.view_layer.update()
    return out


def finish(piece: str, out: pathlib.Path, generator: str, lods: list[bpy.types.Object], col: bpy.types.Object,
           maps: Maps, sizes: dict[str, int], lod2_drops: dict[str, str], stats: dict) -> None:
    """Budget and density checks, maps, GLB and reports into `out`."""
    tris = tuple(geom.tri_count(o) for o in lods)
    texel = slot_density(lods[0], maps.size)
    vs = [v.co for v in lods[0].data.vertices]
    reach = max(math.hypot(v.co.x, v.co.y) for o in lods for v in o.data.vertices)
    ground = max(math.hypot(v.co.x, v.co.y) for v in col.data.vertices)
    shape = {"z": [round(min(v.z for v in vs), 3), round(max(v.z for v in vs), 3)], "reach": round(reach, 3),
             "colliderReach": round(ground, 3),
             "x": [round(min(v.x for v in vs), 3), round(max(v.x for v in vs), 3)],
             "y": [round(min(v.y for v in vs), 3), round(max(v.y for v in vs), 3)]}
    print(f"{piece}: tris per LOD {tris}, texel {texel}, shape {shape}, {stats}")
    budgets.check(tris, "prop", piece)
    assert all(t["median"] >= 256 for t in texel.values()), texel
    col.name = col.data.name = f"{piece}_collider"
    col["collider"] = "hull"
    maps.write(piece, out, sizes)
    root = scene.empty(piece)
    for o in [*lods, col]:
        o.parent = root
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(
        str(out / "bake-report.json"), receiverSignature=maps.signature(),
        device="none (numpy-drawn atlas, no Cycles bake)", samples=0, marginPx=0,
        channels={c: {"size": s, "colorspace": "srgb" if c == "albedo" else "linear"} for c, s in sizes.items()},
        texelDensityPxPerM=texel, bakeStats=stats, shape=shape, lod2Drops=lod2_drops,
        skipped=os.environ.get("HEXW_SKIP_BAKE") == "1")
