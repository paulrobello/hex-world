"""Writes town-junction.json: a three-way town junction at (0, 1) with a town street on each arm and meadows
between, from above, at the corner, on foot and at night. Run from the repo root."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
AP = 13.856
X, Z = AP, 24.0  # the junction's centre; it lands turned so its arms leave south-east, west and north-east

out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]


for tile, q, r in (("town_junction", 0, 1), ("town_street", 0, 2), ("town_street", -1, 1), ("town_street", 1, 0),
                   ("meadow", 1, 1), ("meadow", -1, 2), ("meadow", 0, 0)):
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 900}, {"cmd": "dump_state", "name": "town-junction-state"}]


def shot(name, pos, look, wait=20):
    out.extend([{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": wait},
                {"cmd": "screenshot", "name": name}])


shot("junction-play", [X + 6, 40, Z + 42], [X, 0, Z])
shot("junction-close", [X + 13, 14, Z + 17], [X, 1, Z])
shot("junction-corner", [X - 4, 6, Z - 1], [X + 5, 0.5, Z + 1])
shot("junction-top", [X, 46, Z + 0.5], [X, 0, Z])
shot("junction-join", [X - 6, 9, Z + 13], [X - 14, 0, Z + 1])
out += [{"cmd": "walk", "on": True}, {"cmd": "wait", "frames": 60}]
out += [{"cmd": "walk_to", "x": X + 9, "z": Z - 1, "heading": 272, "pitch": -3}, {"cmd": "wait", "frames": 30}]
for i in range(4):
    out += [{"cmd": "screenshot", "name": f"junction-walk-{i}"}, {"cmd": "wait", "frames": 420}]
out += [{"cmd": "dump_state", "name": "town-junction-late"}, {"cmd": "set_time_of_day", "hour": 21.5},
        {"cmd": "wait", "frames": 90}, {"cmd": "screenshot", "name": "junction-night"}, {"cmd": "exit"}]
(HERE / "town-junction.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
