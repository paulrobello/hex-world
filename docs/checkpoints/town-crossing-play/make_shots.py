"""Writes the scripts for the town crossing's in-game pictures: a street with a crossing between two junctions, two
house clusters at each. Run from the repo root.

scout.json      dumps the state every 20 frames for a minute and a half, to find when a car waits for people
crossing.json   the pictures and the clip, from the frame given: make_shots.py <frame>"""
import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
R = 16.0


def at(q, r):
    return R * math.sqrt(3) * (q + r / 2), R * 1.5 * r


START = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
# In this order each road tile has one legal rotation: the meadows above close the edges beside the road.
for tile, q, r in (("meadow", 0, 1), ("meadow", 1, 1), ("meadow", 2, 1), ("meadow", 3, 1),
                   ("town_street", 0, 2), ("town_crossing", 1, 2), ("town_street", 2, 2),
                   ("meadow", -1, 3), ("meadow", 0, 3), ("meadow", 1, 3), ("meadow", 2, 3),
                   ("town_junction", -1, 2), ("town_junction", 3, 2),
                   ("house_cluster", -1, 1), ("house_cluster", -2, 3), ("house_cluster", 4, 1), ("house_cluster", 3, 3)):
    START += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
START += [{"cmd": "wait", "frames": 900}]
X, Z = at(1, 2)
# Through the gap east of the near shops, which hide the crossing from anywhere nearer the middle.
CLIP = {"pos": [X + 13, 8, Z + 8.5], "look_at": [X - 1, 0.2, Z - 0.8]}


def write(name, cmds):
    cmds = cmds + [{"cmd": "exit"}]
    (HERE / name).write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in cmds) + "\n]\n")


scout = START + [{"cmd": "camera", **CLIP}]
for i in range(270):
    scout += [{"cmd": "wait", "frames": 20}, {"cmd": "dump_state", "name": f"scout-{i:03d}"}]
write("scout.json", scout + [{"cmd": "screenshot", "name": "scout"}])

if len(sys.argv) > 1:
    out = START + [{"cmd": "camera", **CLIP}, {"cmd": "wait", "frames": int(sys.argv[1])}]
    for i in range(300):
        out += [{"cmd": "screenshot", "name": f"cross-walk-{i:03d}"}, {"cmd": "wait", "frames": 2}]
    out += [{"cmd": "dump_state", "name": "crossing-state"}]
    for name, pos, look in (("play", [X + 6, 62, Z + 58], [X, 0, Z]),
                            ("close", [X + 8.5, 4.5, Z + 5.2], [X - 0.5, 0.6, Z - 1]),
                            ("top", [X, 40, Z + 0.5], [X, 0, Z]),
                            ("eye", [X - 5.6, 1.9, Z + 4.6], [X + 1.5, 0.9, Z - 1.5]),
                            ("far", [X + 20, 150, Z + 140], [X, 0, Z])):
        out += [{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": 20},
                {"cmd": "screenshot", "name": f"crossing-{name}"}]
    out += [{"cmd": "set_time_of_day", "hour": 21.0}, {"cmd": "wait", "frames": 90}]
    for name, pos, look in (("night", [X + 13, 8, Z + 8.5], [X - 1, 0.6, Z - 0.8]), ("night-high", [X + 6, 42, Z + 40], [X, 0, Z])):
        out += [{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": 20},
                {"cmd": "screenshot", "name": f"crossing-{name}"}]
    write("crossing.json", out)
