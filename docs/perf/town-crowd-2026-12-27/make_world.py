"""Writes world.json: the saved 2,066-tile world (`docs/perf/post-arc001-2026-10-16/local-world.hexworld`) with 36 of
its straight roads replaced by town streets, home to 216 people, so High shows its 200. Load the save, run this,
and `--save` the result. The saved world itself is the comparison: the same roads without pavements or people."""
import json
import pathlib

CELLS = [[-26, 22], [-26, 23], [-26, 24], [-26, 25], [-26, 26], [-25, 16], [-25, 17], [-25, 22], [-25, 23], [-25, 24], [-25, 25], [-24, 18], [-24, 19], [-23, 22], [-23, 23], [-22, 21], [-22, 22], [-22, 23], [-22, 24], [-22, 25], [-21, 14], [-21, 15], [-21, 16], [-21, 17], [-21, 18], [-21, 19], [-21, 20], [-21, 21], [-21, 22], [-21, 23], [-21, 24], [-19, 14], [-19, 15], [-19, 16], [-19, 17], [-19, 18]]
CENTRE = (-341.4, 488.7)
out = [{"cmd": "wait", "frames": 60}, {"cmd": "select_tile", "id": "town_street"}]
out += [{"cmd": "replace", "q": q, "r": r} for q, r in CELLS]
x, z = CENTRE
out += [{"cmd": "wait", "frames": 1200}, {"cmd": "camera", "pos": [x, 90, z + 120], "look_at": [x, 0, z]},
        {"cmd": "wait", "frames": 120}, {"cmd": "dump_state", "name": "crowd-world-town_street"},
        {"cmd": "screenshot", "name": "crowd-world-town_street"}, {"cmd": "exit"}]
(pathlib.Path(__file__).parent / "world.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
