"""Writes closeup-sea.json: the mackerel school from a boat's eye and nearer, in the fish_mackerel checkpoint's world
at the moment of its framed sea shots. Run from the repo root."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
script = json.loads((HERE.parent / "fish_mackerel/mackerel.json").read_text())
n = next(i for i, c in enumerate(script) if c.get("name") == "mk-sea-play")
out = [c for c in script[:n] if c["cmd"] not in ("screenshot", "dump_state")]
out += [{"cmd": "photo", "dof": "off", "pause_agents": False, "fov": 60}]
VIEWS = (("eye", (5.0, 1.7, 5.0)), ("over", (1.2, 1.4, 1.6)), ("near", (0.9, 0.7, 1.1)), ("top", (0.1, 1.2, 0.2)))
for k, (x, z) in enumerate(((49.0, 25.0), (51.5, 20.9), (50.0, 23.0))):
    for name, (dx, y, dz) in VIEWS:
        out += [{"cmd": "camera", "pos": [x + dx, y, z + dz], "look_at": [x, -1.2, z]}, {"cmd": "wait", "frames": 2},
                {"cmd": "screenshot", "name": f"sea-{k}-{name}"}, {"cmd": "wait", "frames": 2}]
out += [{"cmd": "exit"}]
(HERE / "closeup-sea.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
