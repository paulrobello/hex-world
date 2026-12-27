"""Variants of the town street's buildings (docs/kit/town-contract.md, "Variants"; owner TPQ2 O1, 2026-12-27):
town_shop_sage, town_shop_cream and town_house_mirror. Each is its approved original's own geometry, driven
from here with other colours, window dressing or hand, so it keeps the original's footprint, origin,
threshold and collider. The originals' files are imported and never edited, so they still build as approved.

`generator_deps` follows only `_*.py` imports, so the original's hash goes into the bake report's
`layout.base`. Frame and pipeline: _town_buildings.py."""
import contextlib
import pathlib

from mathutils import Vector

import _town_buildings as t
import town_shop as shop
from lib import bake

HERE = pathlib.Path(__file__).resolve().parent


class Through(t.Mesh):
    """Draws into `m` after `fn(pts, slot, expect)` has changed the face. Boxes go face by face through it."""

    def __init__(self, m, fn):
        self.m, self.fn = m, fn

    def face(self, pts, slot, expect=None, uvs=None):
        assert uvs is None
        return self.m.face(*self.fn([Vector(p) for p in pts], slot, None if expect is None else Vector(expect)))


@contextlib.contextmanager
def swapped(module, **attrs):
    """Module globals replaced for the length of one build."""
    old = {k: getattr(module, k) for k in attrs}
    try:
        for k, v in attrs.items():
            setattr(module, k, v)
        yield
    finally:
        for k, v in old.items():
            setattr(module, k, v)


def base(module):
    p = HERE / f"{module.P}.py"
    return {"path": f"scripts/blender/kit/{p.name}", "sha256": bake.sha256_file(str(p))}


def mirrored(pts, slot, expect):
    """Left to right: y negated, and the corner order reversed so the face still looks outward. It runs
    before the unwrap and the bake, so UVs, tangents and AO belong to the mirrored mesh; brick and render
    are laid by the shader from the wall's own normal and position and are never reversed."""
    def flip(p):
        return Vector((p.x, -p.y, p.z))
    return [flip(p) for p in reversed(pts)], slot, None if expect is None else flip(expect)


def poly(m, w, s, u, z, pts, slot, out=0.005):
    """A flat shape standing at (u, z) on the display glass."""
    m.face([w.p(u + p, z + q, out) for p, q in pts], s[slot], w.n)


def rect(m, w, s, u0, z0, u1, z1, slot, out=0.005):
    poly(m, w, s, 0, 0, [(u0, z0), (u1, z0), (u1, z1), (u0, z1)], slot, out)


def curtained(slot):
    """town_shop.sash with a pair of curtains drawn back behind the glazing bars of the street windows (ref-1)."""
    plain = shop.sash

    def sash(m, wall, hole, s, lod, minor=False):
        plain(m, wall, hole, s, lod, minor)
        if lod == 2 or minor:
            return
        out = 0.005 - (shop.REVEAL if lod == 0 else 0.02)  # LOD1's glass lies in the frame's plane
        u, z, w, h = hole
        z0, z1, half = z + 0.06, z + h - 0.06, w / 2 - 0.06
        for sd in (-1, 1):
            # Full at the head, gathered at a tie, then falling straight.
            pts = [(half, z0), (half, z1), (half - 0.2, z1), (half - 0.1, z0 + 0.42), (half - 0.13, z0)]
            m.face([wall.p(u + sd * p, q, out) for p, q in pts], s[slot], wall.n)
    return sash


def build_shop(lod, m, s, piece, curtain, goods, bars=None):
    """town_shop's build under its own slate pattern, curtains, goods and (bars) display glazing."""
    with swapped(shop, P=piece, sash=curtained(curtain), goods=goods), swapped(t, bars=bars or t.bars):
        shop.build(lod, m, s)
