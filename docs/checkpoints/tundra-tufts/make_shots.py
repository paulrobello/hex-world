"""Writes the tundra tufts' two shot scripts: tundra-tufts.json, the review views, taken from the same
cameras by the build with the tufts and by the base commit's, and tuft-motion.json, runs of consecutive
frames that tuft_motion.py measures. The world is docs/checkpoints/tundra/tundra.json's: one tundra alone in
meadow and a group of fourteen. From the repo root: python3 docs/checkpoints/tundra-tufts/make_shots.py"""
import json

BUILD = []
for c in json.load(open("docs/checkpoints/tundra/tundra.json")):
    if c["cmd"] == "camera":
        break
    BUILD.append(c)


def w(q, r):
    return 27.7128 * (q + r / 2), 24.0 * r


ox, oz = w(-2, 0)
gx, gz = w(5, 0)
ONE = ((ox + 4, 34, oz + 36), (ox, 0, oz + 1))
GROUP = ((gx + 4, 78, gz + 92), (gx, 0, gz + 8))
CLOSE = ((ox + 6, 13, oz + 21), (ox - 2, 0, oz + 5))
c = []


def cam(view, name, wait=60, dump=False):
    c.append({"cmd": "camera", "pos": [round(v, 2) for v in view[0]], "look_at": [round(v, 2) for v in view[1]]})
    c.append({"cmd": "wait", "frames": wait})
    c.append({"cmd": "screenshot", "name": name})
    if dump:
        c.append({"cmd": "dump_state", "name": name + "-state"})


def write(name):
    c.extend([{"cmd": "wait", "frames": 30}, {"cmd": "exit"}])
    with open(f"docs/checkpoints/tundra-tufts/{name}.json", "w") as f:
        f.write("[\n" + ",\n".join("  " + json.dumps(x) for x in c) + "\n]\n")


c += BUILD
cam(ONE, "one", dump=True)
cam(GROUP, "group", dump=True)
cam(((gx + 2, 128, gz + 14), (gx + 2, 0, gz)), "group-top", dump=True)
write("tundra-tufts-quick")  # the three play views, for tuning; not committed evidence
c = c[:-2]
cam(CLOSE, "rim-close")
mx, mz = w(3, 0)
cam(((mx - 20, 8, mz + 13), (mx - 12, 0, mz - 1)), "meadow-seam", dump=True)
fx, fz = (w(2, 1)[0] + w(3, 1)[0]) / 2, w(3, 1)[1]
cam(((fx + 9, 8, fz + 13), (fx, 0, fz - 1)), "forest-seam")
dx, dz = (w(6, 0)[0] + w(7, 0)[0]) / 2, w(6, 0)[1]
cam(((dx + 2, 9, dz + 15), (dx, 0, dz)), "desert-seam")
sx = (w(4, 0)[0] + w(5, 0)[0]) / 2
cam(((sx + 3, 7, 13), (sx, 0, 1)), "seam-close")
qx, qz = w(5, 2)
cam(((qx + 8, 10, qz + 27), (qx + 2, 0, qz + 11)), "corner")
for d in (180, 430):
    k = d / 95.0
    cam(((gx + 5 * k, 55 * k, gz + 8 + 77 * k), (gx, 0, gz + 8)), f"far-{d}", dump=True)
for season in ("autumn", "winter"):
    c.append({"cmd": "set_season", "season": season})
    c.append({"cmd": "wait", "frames": 420})
    cam(CLOSE, season)
    cam(GROUP, season + "-group")
c.append({"cmd": "set_season", "season": "summer"})
c.append({"cmd": "wait", "frames": 420})
c.append({"cmd": "set_time_of_day", "hour": 22})
cam(CLOSE, "night", 120)
c.append({"cmd": "set_time_of_day", "hour": 12})
c.append({"cmd": "wait", "frames": 60})
# A tundra placed beside the group's north-east tile, then taken away again.
ex, ez = w(7, -1)
EDGE = ((ex + 10, 22, ez + 16), (ex + 6, 0, ez - 11))
cam(EDGE, "neighbour-0-before")
c += [{"cmd": "select_tile", "id": "tundra"}, {"cmd": "place", "q": 8, "r": -2}, {"cmd": "unpin"},
      {"cmd": "set_tool", "mode": "bulldoze"}, {"cmd": "hover", "q": 16, "r": -14}, {"cmd": "wait", "frames": 240}]
cam(EDGE, "neighbour-1-placed")
c += [{"cmd": "undo"}, {"cmd": "wait", "frames": 240}]
cam(EDGE, "neighbour-2-removed")
c += [{"cmd": "walk", "on": True, "pointer_lock": None}, {"cmd": "wait", "frames": 30}]
for name, x, z, h, p in (("eye-rim", ox + 10, 16.0, 335, -14), ("eye-moss", ox + 3.4, 4.6, 150, -12)):
    c += [{"cmd": "walk_to", "x": round(x, 2), "z": z, "heading": h, "pitch": p}, {"cmd": "wait", "frames": 90},
          {"cmd": "screenshot", "name": name}]
write("tundra-tufts")
# Consecutive frames of the lone tundra's south rim with a birch and a boulder in one view: camera held
# (wind only) and drifting 5 cm a frame, near and far (docs/checkpoints/straw-tuft's method).
c = list(BUILD)
AT = (ox + 0.9, 0.3, 3.0)
for dist in (60, 110):
    for mode in ("held", "drift"):
        for k in range(16):
            x = AT[0] + (0.05 * k if mode == "drift" else 0.0)
            c.append({"cmd": "camera", "pos": [round(x + 0.05 * dist, 3), round(0.65 * dist, 3), round(AT[2] + 0.76 * dist, 3)],
                      "look_at": [round(x, 3), AT[1], AT[2]]})
            c.append({"cmd": "wait", "frames": 60 if k == 0 else 1})
            c.append({"cmd": "screenshot", "name": f"tuft-{mode}-{dist}-{k:02d}"})
write("tuft-motion")
