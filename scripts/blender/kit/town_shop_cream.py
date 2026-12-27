"""town_shop_cream: town_shop with a cream-painted render front and a dark blue shopfront and sashes, brick at
the sides and back (pack `town`; owner TPQ2 O1; approved refs assets-source/refs/town_street, ref-1's right
building and ref-3's shopfront). Books stand in the display windows under half-drawn blinds.

Nine slots, as town_shop: the front's `render` (the plaster set, cream) also draws what town_shop's `cream`
did, and the sashes take the shopfront's paint. Frame and collider are town_shop's. Method: _town_variants.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import bmesh
from mathutils import Vector

import _town_buildings as t
import _town_variants as v
from _town_variants import poly, rect, shop

P = "town_shop_cream"
LOOKS = {("render" if k == "cream" else k): look for k, look in shop.LOOKS.items()}
LOOKS.update({
    "render": ((1.25, 1.15, 0.9), 0.9, (1.0, 0.5, 0.0), "plaster"),
    "paint": ((0.036, 0.085, 0.15), 0.5, (1.0, 0.3, 0.0), None),
    "pots": ((0.5, 0.19, 0.095), 0.85, (1.0, 0.35, 0.0), "plaster"),
})
JOINERY = "@cream"  # town_shop's cream slot, told apart from the render until the face is drawn


def blind(m, w, s, a, side):
    """A blind drawn part way down inside the display glass, `a` the window's left edge."""
    b = a + shop.SF - shop.PIL - shop.LOB_F - 0.09
    z = shop.G1 - (0.4 if side < 0 else 0.62)
    rect(m, w, s, a, z, b, shop.G1, "stone")
    rect(m, w, s, a, z - 0.035, b, z, "iron")


def goods(m, w, s, a, side):
    """A row of books, one lying pile and a book open on a stand, under the blind."""
    z = shop.G0
    blind(m, w, s, a, side)
    row = [("pots", 0.055, 0.27), ("slate", 0.045, 0.31), ("stone", 0.06, 0.25), ("iron", 0.05, 0.3),
           ("pots", 0.045, 0.23), ("slate_light", 0.06, 0.28), ("stone", 0.05, 0.31), ("pots", 0.05, 0.26)]
    u = a + (0.07 if side < 0 else 0.66)
    for slot, wide, h in row if side < 0 else row[::-1]:
        rect(m, w, s, u, z, u + wide, z + h, slot)
        u += wide + 0.006
    u = a + (0.68 if side < 0 else 0.33)
    for k, (slot, half) in enumerate((("slate", 0.15), ("pots", 0.135), ("render", 0.12))):
        rect(m, w, s, u - half, z + 0.05 * k, u + half, z + 0.05 * k + 0.044, slot)
    u = a + (1.02 if side < 0 else 0.33)
    z += 0.0 if side < 0 else 0.15
    poly(m, w, s, u, z, [(-0.13, 0.03), (0, 0), (0, 0.18), (-0.13, 0.21)], "render")
    poly(m, w, s, u, z, [(0, 0), (0.13, 0.03), (0.13, 0.21), (0, 0.18)], "stone")


def build(lod, m, s):
    def repaint(pts, slot, expect):
        if slot == s["brick"] and min(p.x for p in pts) > -shop.REVEAL - 1e-4 and max(p.x for p in pts) < 1e-4:
            slot = s["render"]  # the front wall, its piers and its window reveals
        elif slot == JOINERY:
            slot = s["paint"] if min(p.z for p in pts) > shop.CORNICE else s["render"]
        return pts, slot, expect
    v.build_shop(lod, v.Through(m, repaint), {**s, "cream": JOINERY}, P, "stone", goods)
    if lod == 1:  # 1.2 m wide: it would pop where LOD1 takes over (150 m)
        w = t.Wall((1, 0, 0), (shop.GX, 0, 0))
        for side, a in ((-1, shop.PIL - shop.SF), (1, shop.LOB_F + 0.09)):
            blind(m, w, s, a, side)
    # One UV island for the wall: BC7 leaves up to 4/255 in the masks' B along an island's edge, which drew
    # pale lines across the cream at night where the wall is cut at the window heads and sills.
    wall = {x for f in m.bm.faces if f.material_index == m.idx[s["render"]] for x in f.verts
            if all(abs(y.co.x) < 1e-5 for y in f.verts)}
    bmesh.ops.remove_doubles(m.bm, verts=[x for x in m.bm.verts if x in wall], dist=1e-4)
    return m


if __name__ == "__main__":
    t.build_piece(P, build, LOOKS, shop.HALF,
                  (Vector((shop.XB - 0.05, -2.63, t.DROP)), Vector((t.FRONT, shop.W + 0.05, shop.RIDGE))),
                  shop.LOD2_DROPS, __file__,
                  {"base": v.base(shop), "door": {"y": 0.0, "width": 0.8, "sill": shop.FLOOR, "x": shop.LOB_X},
                   "walls": [shop.XB, -shop.W, 0.0, shop.W], "ridge": shop.RIDGE, "stackTop": 9.26})
