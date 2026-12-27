"""town_house_mirror: town_house mirrored left to right, stacks, door and downpipes included (pack `town`;
owner TPQ2 O1; approved refs assets-source/refs/town_street, ref-1's left house). Its render is a paler
limewash and its pots are ref-1's buff clay, so the two hands do not read as one house turned round.

The collider keeps town_house's own box, because the variant stands in the same slots: the stack, now on
the -y side, stands 5 cm outside it. Method: _town_variants.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

from mathutils import Vector

import _town_buildings as t
import _town_variants as v
import town_house as house

P = "town_house_mirror"
LOOKS = {**house.LOOKS,
         "walls": ((1.0, 0.94, 0.78), 0.9, (1.0, 0.5, 0.0), "plaster"),
         "pots": ((0.52, 0.33, 0.16), 0.85, (1.0, 0.35, 0.0), "plaster")}


def build(lod, m, s):
    house.build(lod, v.Through(m, v.mirrored), s)
    return m


if __name__ == "__main__":
    t.build_piece(P, build, LOOKS, house.HALF,
                  (Vector((house.XB - 0.05, house.YL - 0.05, t.DROP)), Vector((t.FRONT, house.YR + 0.49, house.RIDGE))),
                  house.LOD2_DROPS, __file__,
                  {"base": v.base(house), "door": {"y": -house.DOOR[0], "width": house.DOOR[1], "sill": house.DOOR[2]},
                   "walls": [house.XB, -house.YR, house.JET, -house.YL], "ridge": house.RIDGE, "stackTop": 9.39})
