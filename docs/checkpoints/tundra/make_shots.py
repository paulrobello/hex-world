"""Writes the tundra's review shot script (P6), tundra.json. Prop positions are the layout's at world seed 1,
so a change to the tundra's scatter rules moves them. From the repo root:
python3 docs/checkpoints/tundra/make_shots.py"""
import json


def w(q, r):
    return 27.7128 * (q + r / 2), 24.0 * r


c, sel = [], [None]


def do(cmd, **kw):
    c.append({"cmd": cmd, **kw})


def put(tile, *cells):
    for q, r in cells:
        if sel[0] != tile:
            do("select_tile", id=tile)
            sel[0] = tile
        do("place", q=q, r=r)


def cam(pos, at, name, wait=60):
    do("camera", pos=[round(v, 2) for v in pos], look_at=[round(v, 2) for v in at])
    do("wait", frames=wait)
    do("screenshot", name=name)


put("meadow", (1, 0), (2, 0), (-1, 0), (-1, -1), (0, -1), (-1, 1), (0, 1))
put("tundra", (-2, 0))  # one tile alone in meadow
put("meadow", (-2, -1), (-3, 0), (-3, 1), (-2, 1))
# The group: fourteen tundra tiles, turned by cell.
put("tundra", (3, 0), (4, 0), (5, 0), (6, 0), (4, -1), (5, -1), (6, -1), (7, -1), (5, -2), (6, -2), (3, 1), (4, 1), (5, 1),
    (6, 1))
put("forest", (2, 1), (2, 2), (1, 2))
put("meadow", (1, 1), (2, -1), (3, -1), (4, -2))
put("desert", (7, 0), (8, 0), (8, -1), (7, 1))
put("tundra", (3, 2), (4, 2), (5, 2))
put("road_straight", (3, 3), (4, 3), (2, 3), (5, 3))
put("tundra", (2, 4), (3, 4), (4, 4))
do("unpin")
do("set_tool", mode="bulldoze")
do("hover", q=16, r=-14)
do("wait", frames=420)
gx, gz = w(5, 0)
GROUP = ((gx + 4, 78, gz + 92), (gx, 0, gz + 8))
TOP = ((gx + 2, 128, gz + 14), (gx + 2, 0, gz))
x, z = w(-2, 0)
cam((x + 4, 34, z + 36), (x, 0, z + 1), "tundra-one")
cam(*GROUP, "tundra-group")
cam(*TOP, "tundra-group-top")
sx = (w(4, 0)[0] + w(5, 0)[0]) / 2
cam((sx + 3, 7, 13), (sx, 0, 1), "tundra-seam-close")
cam((sx + 8, 2.4, 20), (sx - 6, 0.3, -4), "tundra-seam-low")
mx, mz = w(3, 0)
cam((mx - 20, 8, mz + 13), (mx - 12, 0, mz - 1), "tundra-meadow-seam")
fx, fz = (w(2, 1)[0] + w(3, 1)[0]) / 2, w(3, 1)[1]
cam((fx + 9, 8, fz + 13), (fx, 0, fz - 1), "tundra-forest-seam")
dx, dz = (w(6, 0)[0] + w(7, 0)[0]) / 2, w(6, 0)[1]
cam((dx + 2, 9, dz + 15), (dx, 0, dz), "tundra-desert-seam")
rx, rz = w(3, 3)
cam((rx + 30, 40, rz + 46), (rx + 16, 0, rz - 2), "tundra-road")
do("dump_state", name="tundra-state")
# Old snow in (4, 0)'s hollow, (x, z) from the layout at world seed 1.
ox, oz = 105.56, -3.17
cam((ox + 2, 5, oz + 7), (ox, 0, oz), "tundra-snow-close")
cam((ox + 3.4, 1.3, oz + 3.6), (ox + 1.2, 0, oz + 0.6), "tundra-snow-edge")
# (4, 0)'s boulders, birch, cushion and small snow patch; then the group's middle at play distance.
cam((149, 26, 40), (143, 0, 2), "tundra-props-play")
cam((116.5, 3.2, 2.2), (115, 0.4, -5.2), "tundra-props-close")
cam((122.5, 1.7, -0.5), (112, 0.6, -5.5), "tundra-props-eye")
BIRCH = ((120.6, 1.3, -2.6), (119.71, 0.35, -5.31))
cam(*BIRCH, "tundra-birch")
do("set_season", season="autumn")
do("wait", frames=420)
cam(*GROUP, "tundra-autumn")
do("set_season", season="winter")
do("wait", frames=420)
cam(*GROUP, "tundra-winter")
cam(*TOP, "tundra-winter-top")
cam(*BIRCH, "tundra-winter-birch")
cam((149, 26, 40), (143, 0, 2), "tundra-winter-props")
do("set_season", season="summer")
do("wait", frames=420)
do("set_weather", wetness=1.0)
cam(*GROUP, "tundra-wet")
do("set_weather", wetness=0.0)
do("set_time_of_day", hour=22)
cam(*GROUP, "tundra-night", 120)
do("set_time_of_day", hour=12)
do("wait", frames=60)
do("debug", force_lod="2")
cam((gx + 30, 150, gz + 230), (gx, 0, gz + 8), "tundra-lod2-far")
do("debug", force_lod="auto")
do("walk", on=True, pointer_lock=None)
do("wait", frames=30)
ex, ez = w(4, 1)
for name, px, pz, h, p in (("tundra-eye", ex - 9, ez + 3, 60, -6), ("tundra-eye-rim", mx - 15, 2, 95, -8)):
    do("walk_to", x=round(px, 2), z=round(pz, 2), heading=h, pitch=p)
    do("wait", frames=90)
    do("screenshot", name=name)
do("wait", frames=30)
do("exit")
with open("docs/checkpoints/tundra/tundra.json", "w") as f:
    f.write("[\n" + ",\n".join("  " + json.dumps(x) for x in c) + "\n]\n")
