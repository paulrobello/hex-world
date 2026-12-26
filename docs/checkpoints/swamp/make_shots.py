"""Writes the swamp's review shot script (P6), swamp.json. From the repo root:
python3 docs/checkpoints/swamp/make_shots.py"""
import json


def w(q, r):
    return 27.7128 * (q + r / 2), 24.0 * r


c, sel = [], [None]


def do(cmd, **kw):
    c.append({"cmd": cmd, **kw})


want = {}


def put(tile, *cells, **kw):
    for cell in cells:
        assert cell not in want, cell
        want[cell] = (tile, kw)


def place_all():
    """Places every tile once it touches one already there: the game refuses a tile on its own."""
    have = {(0, 0)}
    while want:
        n = len(want)
        for (q, r), (tile, kw) in list(want.items()):
            if any((q + dq, r + dr) in have for dq, dr in ((1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1))):
                if sel[0] != tile:
                    do("select_tile", id=tile)
                    sel[0] = tile
                do("place", q=q, r=r, **kw)
                have.add((q, r))
                del want[(q, r)]
        assert len(want) < n, f"never touch the world: {sorted(want)}"


def cam(pos, at, name, wait=60):
    do("camera", pos=[round(v, 2) for v in pos], look_at=[round(v, 2) for v in at])
    do("wait", frames=wait)
    do("screenshot", name=name)


put("meadow", (1, 0), (2, 0), (-1, 0), (0, -1), (-1, 1), (0, 1), (1, -1))
# One tile of each kind alone in meadow.
put("swamp_pool", (-2, 0))
put("meadow", (-2, -1), (-1, -1), (-3, 0), (-3, 1), (-2, 1))
put("swamp", (-1, -2))
put("meadow", (0, -2), (0, -3), (-1, -3), (-2, -2))
# The group: fourteen tiles of both kinds, turned by cell.
put("swamp_pool", (3, 0), (5, 0), (6, 0), (4, -1), (7, -1), (5, -2), (3, 1), (5, 1))
put("swamp", (4, 0), (5, -1), (6, -1), (6, -2), (4, 1), (6, 1))
put("forest", (2, 1), (2, 2), (1, 2))
put("meadow", (1, 1), (2, -1), (3, -1), (4, -2))
put("desert", (7, 0), (8, 0), (8, -1))
put("tundra", (7, -2), (8, -2), (7, -3))
put("swamp", (3, 2), (5, 2))
put("swamp_pool", (4, 2))
put("road_straight", (3, 3), (4, 3), (2, 3), (5, 3))
put("swamp", (2, 4), (4, 4))
put("swamp_pool", (3, 4))
# A raised pool tile beside a ground-level one.
put("meadow", (-4, 2), (-3, 2), (-4, 3))
put("swamp_pool", (-5, 3))
put("swamp_pool", (-5, 2), rotation=0, level=1)
place_all()
do("unpin")
do("set_tool", mode="bulldoze")
do("hover", q=16, r=-14)
do("wait", frames=420)
gx, gz = w(5, 0)
GROUP = ((gx + 4, 78, gz + 92), (gx, 0, gz + 8))
TOP = ((gx + 2, 128, gz + 14), (gx + 2, 0, gz))
x, z = w(-2, 0)
cam((x + 4, 34, z + 36), (x, 0, z + 1), "swamp-one-pool")
# ref-1's angle, 31 degrees down, then the same tile from 50 m and 110 m at the play camera's pitch.
cam((x, 22, z + 36), (x, 0.5, z + 0.5), "swamp-ref-angle")
cam((x + 3, 32, z + 38), (x, 0, z), "swamp-pool-50")
cam((x + 6, 70, z + 84), (x, 0, z), "swamp-pool-110")
x, z = w(-1, -2)
cam((x + 4, 34, z + 36), (x, 0, z + 1), "swamp-one")
cam(*GROUP, "swamp-group")
cam(*TOP, "swamp-group-top")
sx = (w(4, 0)[0] + w(5, 0)[0]) / 2
cam((sx + 3, 7, 13), (sx, 0, 1), "swamp-seam-close")
mx, mz = w(3, 0)
cam((mx - 20, 8, mz + 13), (mx - 12, 0, mz - 1), "swamp-meadow-seam")
fx, fz = (w(2, 1)[0] + w(3, 1)[0]) / 2, w(3, 1)[1]
cam((fx + 9, 8, fz + 13), (fx, 0, fz - 1), "swamp-forest-seam")
dx, dz = (w(6, 0)[0] + w(7, 0)[0]) / 2, w(6, 0)[1]
cam((dx + 2, 9, dz + 15), (dx, 0, dz), "swamp-desert-seam")
tx, tz = (w(6, -2)[0] + w(7, -2)[0]) / 2, w(6, -2)[1]
cam((tx + 2, 9, tz + 15), (tx, 0, tz), "swamp-tundra-seam")
rx, rz = w(3, 3)
cam((rx + 30, 40, rz + 46), (rx + 16, 0, rz - 2), "swamp-road")
do("dump_state", name="swamp-state")
px, pz = w(5, 0)
PLAY = ((px + 6, 24, pz + 32), (px, 0, pz + 1))
POOL = ((px + 3, 7.5, pz + 14), (px, -0.2, pz + 1))
LOW = ((px + 1, 1.7, pz + 11.5), (px - 1, -0.3, pz - 3))
cam(*PLAY, "swamp-play")
cam(*POOL, "swamp-pool-close")
cam(*LOW, "swamp-pool-low")
vx, vz = w(-5, 2)
cam((vx + 14, 17, vz + 34), (vx, 2, vz + 4), "swamp-raised")
do("set_season", season="autumn")
do("wait", frames=420)
cam(*GROUP, "swamp-autumn")
do("set_season", season="winter")
do("wait", frames=420)
cam(*GROUP, "swamp-winter")
cam(*TOP, "swamp-winter-top")
cam(*POOL, "swamp-winter-pool")
do("set_season", season="summer")
do("wait", frames=420)
do("set_weather", wetness=1.0)
cam(*GROUP, "swamp-wet")
cam(*POOL, "swamp-wet-pool")
do("set_weather", wetness=0.0)
do("set_time_of_day", hour=22)
cam(*GROUP, "swamp-night", 120)
do("set_time_of_day", hour=12)
do("wait", frames=60)
do("debug", force_lod="1")
cam(*PLAY, "swamp-lod1")
do("debug", force_lod="2")
cam((gx + 30, 150, gz + 230), (gx, 0, gz + 8), "swamp-lod2-far")
do("debug", force_lod="auto")
do("walk", on=True, pointer_lock=None)
do("wait", frames=30)
ex, ez = w(5, 1)
for name, wx, wz, h, p in (("swamp-eye", px - 1, pz + 7.5, 0, -10), ("swamp-eye-rim", mx - 15, 2, 95, -8),
                           ("swamp-wade", ex, ez + 6, 20, -14)):
    do("walk_to", x=round(wx, 2), z=round(wz, 2), heading=h, pitch=p)
    do("wait", frames=90)
    do("screenshot", name=name)
do("wait", frames=30)
do("exit")
with open("docs/checkpoints/swamp/swamp.json", "w") as f:
    f.write("[\n" + ",\n".join("  " + json.dumps(x) for x in c) + "\n]\n")
