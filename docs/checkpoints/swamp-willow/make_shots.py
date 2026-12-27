"""Writes the willows' shot scripts. swamp-willow.json: the review views. swamp-willow-quick.json: the views the look
is tuned on (not committed evidence). swamp-willow-before.json: four of them for main's build. The world is docs/checkpoints/swamp/swamp.json's, so main's build takes the same
views without the willows. From the repo root: python3 docs/checkpoints/swamp-willow/make_shots.py"""
import json
import math

DOCS = "docs/checkpoints/swamp-willow"
BUILD = []
for cmd in json.load(open("docs/checkpoints/swamp/swamp.json")):
    if cmd["cmd"] == "camera":
        break
    BUILD.append(cmd)
c = []


def w(q, r):
    return 27.7128 * (q + r / 2), 24.0 * r


def tree(q, r, turn, at, lean):
    """World position and lean (x, z) of a willow from its tile-local ones; a tile turns by 60 degrees from +x to +z."""
    a = math.radians(60 * turn)
    c_, s_ = math.cos(a), math.sin(a)
    x, z = w(q, r)
    return (x + at[0] * c_ - at[1] * s_, z + at[0] * s_ + at[1] * c_), (lean[0] * c_ - lean[1] * s_, lean[0] * s_ + lean[1] * c_)


# Where world seed 1 puts them: (cell, the tile's turn, place, lean).
BROAD = tree(7, -1, 5, (2.08, -1.31), (0.68, 0.73))
BROAD_2 = tree(5, -2, 5, (7.47, 3.12), (-0.19, -0.98))
SMALL = tree(-2, 0, 4, (7.25, 4.17), (-0.92, -0.38))
PLAIN = tree(5, -1, 3, (2.55, -5.75), (0.03, -1.00))


def do(cmd, **kw):
    c.append({"cmd": cmd, **kw})


def cam(view, name, wait=60, dump=False):
    do("camera", pos=[round(v, 2) for v in view[0]], look_at=[round(v, 2) for v in view[1]])
    do("wait", frames=wait)
    do("screenshot", name=name)
    if dump:
        do("dump_state", name=name + "-state")


def beside(t, out, up, look=3.6, along=1.6, turn=1, back=0.0):
    """A camera `out` metres to the side of the lean, `up` high, looking at the middle of the crown."""
    (x, z), (dx, dz) = t
    sx, sz = -dz * turn, dx * turn
    return (x + along * dx + out * sx + back * dx, up, z + along * dz + out * sz + back * dz), (x + along * dx, look, z + along * dz)


def far(t, d, up):
    (x, z), (dx, dz) = t
    return (x + 1.5 * dx + d * 0.07, up, z + 1.5 * dz + math.sqrt(max(d * d - up * up, 0))), (x + 1.5 * dx, 3.0, z + 1.5 * dz)


def season(name):
    do("set_season", season=name)
    do("wait", frames=420)


def hour(h):
    do("set_time_of_day", hour=h)
    do("wait", frames=120)


def eye(t, name, along, side, look_along, look_side, pitch, shots=1, gap=0):
    """On foot at a place given along the lean and to its side, looking at another."""
    (x, z), (dx, dz) = t
    at = (x + along * dx - side * dz, z + along * dz + side * dx)
    to = (x + look_along * dx - look_side * dz, z + look_along * dz + look_side * dx)
    # Heading 0 looks along -z and grows toward +x.
    h = math.degrees(math.atan2(to[0] - at[0], -(to[1] - at[1]))) % 360
    do("walk", on=True, pointer_lock=None)
    do("wait", frames=30)
    do("walk_to", x=round(at[0], 2), z=round(at[1], 2), heading=round(h, 1), pitch=pitch)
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


gx, gz = w(5, 0)
GROUP = ((gx + 4, 78, gz + 92), (gx, 0, gz + 8))
REF = beside(BROAD, 18, 10.0, look=3.2, along=2.2)
SMALL_SIDE = beside(SMALL, 13, 4.2, look=2.6, along=0.9, turn=-1)
WATER = beside(BROAD, 9, 1.6, look=1.2, along=4.2)

c += BUILD
cam(REF, "ref-angle", dump=True)
cam(beside(BROAD, 17, 5.0, look=3.8, turn=-1), "ref-angle-back")
cam(SMALL_SIDE, "small")
cam(far(BROAD, 50, 32), "broad-50")
cam(far(BROAD, 110, 70), "broad-110")
cam(far(BROAD, 180, 110), "broad-180")
cam(GROUP, "group")
cam(WATER, "over-water")
eye(BROAD, "eye-under", -2.3, 1.5, 1.2, -0.4, 26)
eye(BROAD, "eye-trunk", -0.6, 3.4, 0.2, 0.0, 6)
season("autumn")
cam(REF, "autumn-ref-angle")
season("winter")
cam(REF, "winter-ref-angle")
write("swamp-willow-quick")

RAISED = w(-5, 2)


def seam(a, b, name, up=9.0, out=17.0):
    """Along the shared border of two cells, from a little above."""
    (ax, az), (bx, bz) = w(*a), w(*b)
    mx, mz = (ax + bx) / 2, (az + bz) / 2
    dx, dz = bx - ax, bz - az
    n = math.hypot(dx, dz)
    sx, sz = -dz / n, dx / n
    if sz < 0:
        sx, sz = -sx, -sz
    cam(((mx + sx * out, up, mz + sz * out), (mx, 2.0, mz)), name)


c += BUILD
cam(REF, "ref-angle", dump=True)
cam(beside(BROAD, 17, 5.0, look=3.8, turn=-1), "ref-angle-back")
cam(beside(BROAD, 17, 4.0, look=3.9), "broad-side")
cam(beside(BROAD_2, 17, 6.0, look=3.8, turn=-1), "broad-2")
cam(SMALL_SIDE, "small")
cam(beside(PLAIN, 17, 6.0, look=3.8, turn=-1), "plain-tile")
px, pz = w(-2, 0)
cam(((px + 3, 32, pz + 38), (px, 1, pz)), "lone-pool-50")
cam(((px + 6, 70, pz + 84), (px, 1, pz)), "lone-pool-110")
cam(far(BROAD, 50, 32), "broad-50")
cam(far(BROAD, 110, 70), "broad-110")
cam(far(BROAD, 180, 110), "broad-180-lod1")
cam(far(BROAD, 440, 250), "broad-440-lod2")
cam(GROUP, "group")
cam(WATER, "over-water")
do("screenshot", name="wind-0")
for k in (1, 2, 3):
    do("wait", frames=40)
    do("screenshot", name=f"wind-{k}")
cam(beside(BROAD, 10, 2.4, look=0.7, along=3.2, back=-1.5), "over-water-low")
eye(BROAD, "eye-under", -2.3, 1.5, 1.2, -0.4, 26)
eye(BROAD, "eye-trunk", -0.6, 3.4, 0.2, 0.0, 6)
eye(BROAD, "eye-away", -9.0, 2.0, 1.5, 0.0, 10)
seam((5, -2), (4, -1), "seam-swamp")
mx, mz = w(3, 0)
cam(((mx - 20, 8, mz + 13), (mx - 12, 1, mz - 1)), "seam-meadow")
fx, fz = (w(2, 1)[0] + w(3, 1)[0]) / 2, w(3, 1)[1]
cam(((fx + 9, 8, fz + 13), (fx, 1, fz - 1)), "seam-forest")
seam((7, -1), (8, -1), "seam-desert")
seam((6, -2), (7, -2), "seam-tundra")
seam((4, 2), (4, 3), "seam-road")
seam((2, 4), (2, 3), "seam-road-plain")
rx, rz = RAISED
cam(((rx + 4, 16, rz + 30), (rx, 3, rz + 4)), "raised")
do("set_weather", wetness=1.0, rain=0.8)
do("wait", frames=240)
cam(REF, "rain-ref-angle")
cam(GROUP, "rain-group")
do("set_weather", wetness=0.0, rain=0.0)
do("wait", frames=240)
hour(22)
cam(REF, "night-ref-angle", 120)
cam(GROUP, "night-group", 120)
hour(12)
for s in ("spring", "summer", "autumn", "winter"):
    season(s)
    cam(REF, f"{s}-ref-angle")
    cam(far(BROAD, 50, 32), f"{s}-broad-50")
    cam(GROUP, f"{s}-group")
write("swamp-willow")

# The same views on main's build, for the "before" stills.
c += BUILD
cam(REF, "before-ref-angle")
cam(far(BROAD, 50, 32), "before-broad-50")
cam(far(BROAD, 110, 70), "before-broad-110")
cam(GROUP, "before-group")
write("swamp-willow-before")
