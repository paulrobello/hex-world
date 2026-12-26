"""Writes the swamp blend's shot scripts. swamp-blend.json: the review views, taken from the same cameras by this
branch's build and by the base commit's (ba9d7b5). swamp-blend-quick.json: the views the look is tuned on (not
committed evidence). The world is docs/checkpoints/swamp/swamp.json's and most cameras are swamp-rim's. From the
repo root: python3 docs/checkpoints/swamp-blend/make_shots.py"""
import json

DOCS = "docs/checkpoints/swamp-blend"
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


def hour(h):
    do("set_time_of_day", hour=h)
    do("wait", frames=120)


def eye(*names):
    do("walk", on=True, pointer_lock=None)
    do("wait", frames=30)
    for name in names:
        x, z, h, p = EYES[name.removesuffix("-wet")]
        do("walk_to", x=round(x, 2), z=round(z, 2), heading=h, pitch=p)
        do("wait", frames=90)
        do("screenshot", name=name)
    do("walk", on=False, pointer_lock=None)
    do("wait", frames=30)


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
ONE_TOP = ((ox, 110, oz + 8), (ox, 0, oz))
CLOSE = ((ox + 6, 13, oz + 21), (ox - 2, 0, oz + 5))
POOL_110 = ((px + 6, 70, pz + 84), (px, 0, pz))
GROUP = ((gx + 4, 78, gz + 92), (gx, 0, gz + 8))
TOP = ((gx + 2, 128, gz + 14), (gx + 2, 0, gz))
mx, mz = w(3, 0)
MEADOW = ((mx - 20, 8, mz + 13), (mx - 12, 0, mz - 1))
fx, fz = (w(2, 1)[0] + w(3, 1)[0]) / 2, w(3, 1)[1]
FOREST = ((fx + 9, 8, fz + 13), (fx, 0, fz - 1))
dx, dz = (w(6, 0)[0] + w(7, 0)[0]) / 2, w(6, 0)[1]
DESERT = ((dx + 2, 9, dz + 15), (dx, 0, dz))
tx, tz = (w(6, -2)[0] + w(7, -2)[0]) / 2, w(6, -2)[1]
TUNDRA = ((tx + 2, 9, tz + 15), (tx, 0, tz))
sx = (w(4, 0)[0] + w(5, 0)[0]) / 2
SEAM = ((sx + 3, 7, 13), (sx, 0, 1))
# Two of swamp-rim's eye views, and two that look toward the sun: at noon (heading 124) and at 17:00 (172).
EYES = {"eye-rim": (ox + 9, oz + 13.4, 325, -12), "eye-peat": (ox - 3.5, oz + 4.5, 250, -12),
        "eye-sun": (ox - 6, oz - 4.5, 124, -14), "eye-late": (ox - 1.5, oz - 8, 172, -12)}

c += BUILD
for view, name in ((ONE_50, "one-50"), (ONE_110, "one-110"), (ONE_TOP, "one-top"), (GROUP, "group"), (POOL_110, "pool-110"),
                   (CLOSE, "rim-close"), (SEAM, "swamp-seam"), (MEADOW, "meadow-seam")):
    cam(view, name)
eye("eye-rim", "eye-sun")
write("swamp-blend-quick")

c += BUILD
cam(ONE_50, "one-50")
cam(ONE_110, "one-110")
cam(ONE_TOP, "one-top")
cam(POOL_110, "pool-110")
cam(GROUP, "group", dump=True)
cam(TOP, "group-top")
cam(CLOSE, "rim-close")
cam(MEADOW, "meadow-seam")
cam(FOREST, "forest-seam")
cam(DESERT, "desert-seam")
cam(TUNDRA, "tundra-seam")
cam(SEAM, "swamp-seam")
eye("eye-rim", "eye-peat", "eye-sun")
hour(17)
eye("eye-late")
hour(12)
do("set_weather", wetness=1.0)
cam(ONE_110, "wet-one-110")
cam(GROUP, "wet-group")
eye("eye-sun-wet")
do("set_weather", wetness=0.0)
do("wait", frames=60)
hour(22)
cam(ONE_110, "night-one-110", 120)
cam(GROUP, "night-group", 120)
hour(12)
season("autumn")
cam(ONE_110, "autumn-one-110")
cam(GROUP, "autumn-group")
season("winter")
cam(ONE_110, "winter-one-110")
cam(ONE_50, "winter-one-50")
cam(GROUP, "winter-group")
write("swamp-blend")
