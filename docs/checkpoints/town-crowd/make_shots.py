"""Writes town-crowd.json: two joined town streets by day, people crossing the seam between them, and the crowd
fading out as night falls (`play.folk` in each dump). Run from the repo root."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
AP, Z = 13.856, 24.0  # the street tile (0, 1): centre (AP, Z), its road along +x

out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
for tile, q, r in (("town_street", 0, 1), ("town_street", 1, 1), ("road_straight", 2, 1), ("road_straight", -1, 1),
                   ("meadow", 1, 0), ("meadow", 2, 0), ("meadow", -1, 2), ("meadow", 0, 2), ("meadow", 1, 2)):
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 600}, {"cmd": "walk", "on": True}, {"cmd": "wait", "frames": 60},
        {"cmd": "walk_to", "x": 2 * AP - 5.0, "z": Z, "heading": 90, "pitch": -4}, {"cmd": "wait", "frames": 60}]
for i in range(8):
    out += [{"cmd": "screenshot", "name": f"seam-{i}"}, {"cmd": "dump_state", "name": f"crowd-day-{i}"},
            {"cmd": "wait", "frames": 120}]
NIGHT = json.loads((HERE.parent / "town-street-play" / "town-street.json").read_text())
out += [c for c in NIGHT if c["cmd"] in ("set_time_of_day",)][-1:]
for i in range(8):
    out += [{"cmd": "wait", "frames": 12}, {"cmd": "screenshot", "name": f"dusk-{i}"}]
out += [{"cmd": "wait", "frames": 120}, {"cmd": "dump_state", "name": "crowd-night"}, {"cmd": "exit"}]
(HERE / "town-crowd.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
