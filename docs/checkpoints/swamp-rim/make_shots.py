"""Writes the swamp rim's shot scripts. swamp-rim.json: the review views, taken from the same cameras by this
branch's build and by the base commit's. swamp-rim-quick.json: the views the look is tuned on (not committed
evidence). water-check.json: water that must not change (a crater pool, a spring, a river, a swamp pool in
summer) for water_check.py. The world is docs/checkpoints/swamp/swamp.json's. From the repo root:
python3 docs/checkpoints/swamp-rim/make_shots.py"""
import json

DOCS = "docs/checkpoints/swamp-rim"
BUILD = []
for cmd in json.load(open("docs/checkpoints/swamp/swamp.json")):
    if cmd["cmd"] == "camera":
        break
    BUILD.append(cmd)
c = []


def w(q, r):
    return 27.7128 * (q + r / 2), 24.0 * r


def do(cmd, **kw):
    c.append({"cmd": cmd, **kw})


def cam(view, name, wait=60, dump=False):
    do("camera", pos=[round(v, 2) for v in view[0]], look_at=[round(v, 2) for v in view[1]])
    do("wait", frames=wait)
    do("screenshot", name=name)
    if dump:
        do("dump_state", name=name + "-state")


def season(name):
    do("set_season", season=name)
    do("wait", frames=420)


def write(name):
    do("wait", frames=30)
    do("exit")
    with open(f"{DOCS}/{name}.json", "w") as f:
        f.write("[\n" + ",\n".join("  " + json.dumps(x) for x in c) + "\n]\n")
    c.clear()


ox, oz = w(-1, -2)  # the swamp without pools, alone in meadow
px, pz = w(-2, 0)  # the swamp with pools, alone in meadow
gx, gz = w(5, 0)
ONE_50 = ((ox + 3, 32, oz + 38), (ox, 0, oz))
ONE_110 = ((ox + 6, 70, oz + 84), (ox, 0, oz))
CLOSE = ((ox + 6, 13, oz + 21), (ox - 2, 0, oz + 5))
SEDGE = ((ox - 2.6, 15.5, oz + 26.5), (ox - 3.2, 0.2, oz + 5.5))  # 26 m from a tussock and the south-west rim
GROUP = ((gx + 4, 78, gz + 92), (gx, 0, gz + 8))
TOP = ((gx + 2, 128, gz + 14), (gx + 2, 0, gz))
PLAY = ((gx + 6, 24, gz + 32), (gx, 0, gz + 1))
POOL = ((gx + 3, 7.5, gz + 14), (gx, -0.2, gz + 1))
BANK = ((px - 3, 3.4, pz + 9.5), (px - 6, -0.2, pz + 2.5))
mx, mz = w(3, 0)
MEADOW = ((mx - 20, 8, mz + 13), (mx - 12, 0, mz - 1))


def winter():
    season("winter")
    cam(POOL, "winter-pool-close")
    cam(BANK, "winter-pool-bank")
    cam(PLAY, "winter-pool-play")
    cam(ONE_50, "winter-one-50")
    cam(GROUP, "winter-group")


c += BUILD
for view, name in ((ONE_50, "one-50"), (ONE_110, "one-110"), (SEDGE, "sedge-26"), (GROUP, "group"),
                   (CLOSE, "rim-close"), (MEADOW, "meadow-seam")):
    cam(view, name)
do("walk", on=True, pointer_lock=None)
do("wait", frames=30)
EYES = (("eye-rim", ox + 9, oz + 13.4, 325, -12), ("eye-peat", ox - 3.5, oz + 4.5, 250, -12))
for name, x, z, h, p in EYES:
    do("walk_to", x=round(x, 2), z=round(z, 2), heading=h, pitch=p)
    do("wait", frames=90)
    do("screenshot", name=name)
do("walk", on=False, pointer_lock=None)
winter()
write("swamp-rim-quick")

c += BUILD
cam(ONE_50, "one-50", dump=True)
cam(ONE_110, "one-110")
cam(((px + 3, 32, pz + 38), (px, 0, pz)), "pool-50")
cam(((px + 6, 70, pz + 84), (px, 0, pz)), "pool-110")
cam(((px, 22, pz + 36), (px, 0.5, pz + 0.5)), "ref-angle")  # ref-1's angle, 31 degrees down
cam(GROUP, "group", dump=True)
cam(TOP, "group-top")
cam(CLOSE, "rim-close")
cam(SEDGE, "sedge-26")
cam(MEADOW, "meadow-seam")
fx, fz = (w(2, 1)[0] + w(3, 1)[0]) / 2, w(3, 1)[1]
cam(((fx + 9, 8, fz + 13), (fx, 0, fz - 1)), "forest-seam")
dx, dz = (w(6, 0)[0] + w(7, 0)[0]) / 2, w(6, 0)[1]
cam(((dx + 2, 9, dz + 15), (dx, 0, dz)), "desert-seam")
tx, tz = (w(6, -2)[0] + w(7, -2)[0]) / 2, w(6, -2)[1]
cam(((tx + 2, 9, tz + 15), (tx, 0, tz)), "tundra-seam")
sx = (w(4, 0)[0] + w(5, 0)[0]) / 2
cam(((sx + 3, 7, 13), (sx, 0, 1)), "swamp-seam")
cam(((gx + 5 * 180 / 95, 55 * 180 / 95, gz + 8 + 77 * 180 / 95), (gx, 0, gz + 8)), "far-180")
season("autumn")
cam(CLOSE, "autumn-close")
cam(GROUP, "autumn-group")
winter()
cam(CLOSE, "winter-close")
season("summer")
do("walk", on=True, pointer_lock=None)
do("wait", frames=30)
for name, x, z, h, p in EYES:
    do("walk_to", x=round(x, 2), z=round(z, 2), heading=h, pitch=p)
    do("wait", frames=90)
    do("screenshot", name=name)
write("swamp-rim")

for tile, q, r in (("crater_pool", -1, 1), ("river_spring", 0, 1), ("river_straight", 1, 1), ("meadow", 1, 0),
                   ("swamp_pool", -1, 0), ("meadow", 0, 2), ("meadow", -1, 2)):
    do("select_tile", id=tile)
    do("place", q=q, r=r)
do("unpin")
do("set_tool", mode="bulldoze")
do("hover", q=16, r=-14)
do("wait", frames=600)
kx, kz = w(-1, 1)
rx, rz = w(0, 1)
qx, qz = w(-1, 0)
WATER = (("crater-pool", (kx, 24, kz + 26), (kx, -3, kz)), ("crater-close", (kx, 5, kz + 13), (kx, -3, kz)),
         ("spring", (rx, 14, rz + 18), (rx, -1.4, rz)), ("river", (rx + 32, 14, rz + 18), (rx + 28, -1.4, rz)),
         ("swamp-pool", (qx + 3, 7.5, qz + 14), (qx, -0.2, qz + 1)))
for s in ("summer", "winter"):
    if s == "winter":
        season(s)
    for name, pos, at in WATER:
        cam((pos, at), f"water-{s}-{name}")
write("water-check")
