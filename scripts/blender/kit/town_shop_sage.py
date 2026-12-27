"""town_shop_sage: town_shop with ref-1's sage-green shopfront (pack `town`; owner TPQ2 O1; approved refs
assets-source/refs/town_street, ref-1's right building). The display windows are ref-1's large plain panes
under a transom of small lights, with tea canisters, a teapot and cups on show, and the street windows have
curtains. Slots, frame and collider are town_shop's. Method: _town_variants.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

from mathutils import Vector

import _town_buildings as t
import _town_variants as v
from _town_variants import poly, rect, shop

P = "town_shop_sage"
LOOKS = {**shop.LOOKS, "paint": ((0.275, 0.292, 0.195), 0.5, (1.0, 0.3, 0.0), None)}
TRANSOM = 0.76  # the transom's height up the display glass
plain_bars = t.bars


def bars(m, wall, u0, z0, u1, z1, cols, rows, width, out, slot):
    """One pane under a row of small lights."""
    z = z0 + (z1 - z0) * TRANSOM
    t.flat(m, wall, u0, z - 0.026, u1, z + 0.026, out + 0.002, slot)
    plain_bars(m, wall, u0, z + 0.026, u1, z1, cols, 1, width, out, slot)


def goods(m, w, s, a, side):
    """Tea canisters on a shelf of two heights, and a teapot with cups."""
    z = shop.G0

    def tin(u, z, k, body):
        r, h = 0.095 * k, 0.27 * k
        rect(m, w, s, u - r, z, u + r, z + h, body)
        poly(m, w, s, u, z + h, [(-r * 1.08, 0), (r * 1.08, 0), (r * 0.6, 0.05 * k), (-r * 0.6, 0.05 * k)], "iron")
        rect(m, w, s, u - r * 0.72, z + h * 0.3, u + r * 0.72, z + h * 0.72, "cream", 0.009)

    def cup(u):
        poly(m, w, s, u, z, [(-0.035, 0), (0.035, 0), (0.06, 0.085), (-0.06, 0.085)], "cream")

    def teapot(u):
        poly(m, w, s, u, z, [(-0.07, 0), (0.07, 0), (0.125, 0.08), (0.08, 0.165), (-0.08, 0.165), (-0.125, 0.08)], "slate")
        poly(m, w, s, u, z + 0.165, [(-0.05, 0), (0.05, 0), (0.0, 0.05)], "cream")
        poly(m, w, s, u + 0.1, z, [(0.0, 0.05), (0.08, 0.17), (0.05, 0.17), (0.0, 0.11)], "slate")
    if side < 0:
        rect(m, w, s, a + 0.08, z, a + 0.72, z + 0.16, "stone")  # a display step
        for k, body in enumerate(("pots", "slate", "pots")):
            tin(a + 0.19 + 0.21 * k, z + 0.16, 0.95, body)
        teapot(a + 0.94)
    else:
        teapot(a + 0.2)
        cup(a + 0.44)
        cup(a + 0.59)
        tin(a + 0.8, z, 1.2, "pots")
        tin(a + 1.05, z, 0.95, "slate")


def build(lod, m, s):
    v.build_shop(lod, m, s, P, "stone", goods, bars)
    return m


if __name__ == "__main__":
    t.build_piece(P, build, LOOKS, shop.HALF,
                  (Vector((shop.XB - 0.05, -2.63, t.DROP)), Vector((t.FRONT, shop.W + 0.05, shop.RIDGE))),
                  shop.LOD2_DROPS, __file__,
                  {"base": v.base(shop), "door": {"y": 0.0, "width": 0.8, "sill": shop.FLOOR, "x": shop.LOB_X},
                   "walls": [shop.XB, -shop.W, 0.0, shop.W], "ridge": shop.RIDGE, "stackTop": 9.26})
