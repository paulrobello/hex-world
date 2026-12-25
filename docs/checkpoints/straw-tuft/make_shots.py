"""Writes the straw tufts' two shot scripts: straw-tuft.json, the review views, taken from the same
cameras with and without the tufts, and straw-motion.json, runs of consecutive frames that
straw_motion.py measures. The world is docs/checkpoints/desert/desert.json's: one desert alone in meadow
and a group of fifteen. From the repo root: python3 docs/checkpoints/straw-tuft/make_shots.py"""
import json

BUILD = []
for c in json.load(open("docs/checkpoints/desert/desert.json")):
    if c["cmd"] == "camera":
        break
    BUILD.append(c)
ONE = ((-51.43, 34, 36.0), (-55.43, 0, 1.0))
GROUP = ((120.85, 78, 86.0), (116.85, 0, 10.0))
CLOSE = ((-49.0, 13, 21.0), (-57.0, 0, 5.0))
c = []


def cam(view, name, wait=60, dump=False):
    c.append({"cmd": "camera", "pos": list(view[0]), "look_at": list(view[1])})
    c.append({"cmd": "wait", "frames": wait})
    c.append({"cmd": "screenshot", "name": name})
    if dump:
        c.append({"cmd": "dump_state", "name": name + "-state"})


def write(name):
    c.extend([{"cmd": "wait", "frames": 30}, {"cmd": "exit"}])
    with open(f"docs/checkpoints/straw-tuft/{name}.json", "w") as f:
        f.write("[\n" + ",\n".join("  " + json.dumps(x) for x in c) + "\n]\n")


c += BUILD
cam(ONE, "one", dump=True)
cam(GROUP, "group", dump=True)
cam(((118.85, 118, 34.0), (118.85, 0, 14.0)), "group-top", dump=True)
cam(CLOSE, "rim-close")
cam(((63.14, 8, 13.0), (71.14, 0, -1.0)), "meadow-seam", dump=True)
cam(((92.14, 8, 37.0), (83.14, 0, 23.0)), "forest-seam")
cam(((127.71, 7, 13), (124.71, 0, 1)), "seam-close")
cam(((116.0, 9, 74.0), (110.0, 0, 59.0)), "corner")
for d in (180, 430):
    k = d / 95.0
    cam(((116.85 + 5 * k, 55 * k, 10 + 77 * k), (116.85, 0, 10.0)), f"far-{d}", dump=True)
for season in ("autumn", "winter"):
    c.append({"cmd": "set_season", "season": season})
    c.append({"cmd": "wait", "frames": 420})
    cam(CLOSE, season)
c.append({"cmd": "set_season", "season": "summer"})
c.append({"cmd": "wait", "frames": 420})
c.append({"cmd": "set_time_of_day", "hour": 22})
cam(CLOSE, "night", 120)
c.append({"cmd": "set_time_of_day", "hour": 12})
c.append({"cmd": "wait", "frames": 60})
# A desert placed beside the group's east tile, then taken away again.
EDGE = ((176.0, 22, 6.0), (166.0, 0, -20.0))
cam(EDGE, "neighbour-0-before")
c += [{"cmd": "select_tile", "id": "desert"}, {"cmd": "place", "q": 7, "r": -1}, {"cmd": "unpin"},
      {"cmd": "set_tool", "mode": "bulldoze"}, {"cmd": "hover", "q": 16, "r": -14}, {"cmd": "wait", "frames": 240}]
cam(EDGE, "neighbour-1-placed")
c += [{"cmd": "undo"}, {"cmd": "wait", "frames": 240}]
cam(EDGE, "neighbour-2-removed")
c += [{"cmd": "walk", "on": True, "pointer_lock": None}, {"cmd": "wait", "frames": 30}]
for name, x, z, h, p in (("eye-rim", -45.5, 16.0, 335, -14), ("eye-sand", -52.0, 4.6, 150, -12)):
    c += [{"cmd": "walk_to", "x": x, "z": z, "heading": h, "pitch": p}, {"cmd": "wait", "frames": 90},
          {"cmd": "screenshot", "name": name}]
write("straw-tuft")
# Consecutive frames of the lone desert's south rim, a shrub, a barrel cactus and a small stone in one
# view: camera held (wind only) and drifting 5 cm a frame, near and far (docs/checkpoints/desert's method).
c = list(BUILD)
AT = (-54.5, 0.3, 3.0)
for dist in (60, 110):
    for mode in ("held", "drift"):
        for k in range(16):
            x = AT[0] + (0.05 * k if mode == "drift" else 0.0)
            c.append({"cmd": "camera", "pos": [round(x + 0.05 * dist, 3), round(0.65 * dist, 3), round(AT[2] + 0.76 * dist, 3)],
                      "look_at": [round(x, 3), AT[1], AT[2]]})
            c.append({"cmd": "wait", "frames": 60 if k == 0 else 1})
            c.append({"cmd": "screenshot", "name": f"straw-{mode}-{dist}-{k:02d}"})
write("straw-motion")
