"""Writes closeup-banks.json: the same river bank and hillside 24 m and 144 m from the map's middle, for the ground
texture's projection on slopes. Run from the repo root."""
import json
import pathlib

from make_play import at, look, scene, tiles

SHARP = [{"cmd": "toggle", "what": "photo"}, {"cmd": "photo", "dof": "off", "fov": 60}]
out = []
for n, r in (("24m", 1), ("144m", 6)):
    x, z = at(0, r)
    land = ("meadow", *[(0, k) for k in range(1, r)])
    views = [look(f"across-{n}", (x + 3, z - 6.5), (x + 1, z + 4), up=-1.0), look(f"down-{n}", (x + 4, z - 5.6), (x + 4.6, z - 3.4), up=-1.3)]
    out += scene([*tiles(land, ("river_straight", (0, r), (1, r), (-1, r)), ("meadow", (0, r + 1))), *SHARP], *views)
    out += [{"cmd": "toggle", "what": "photo"}, {"cmd": "wait", "frames": 5}]
    out += scene([*tiles(land, ("hill_meadow", (0, r))), *SHARP], look(f"hill-{n}", (x, z - 13), (x, z - 4), up=1.5))
    out += [{"cmd": "toggle", "what": "photo"}, {"cmd": "wait", "frames": 5}]
out += [{"cmd": "exit"}]
pathlib.Path(__file__).with_name("closeup-banks.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
