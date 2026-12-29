"""Writes kit.json: every straw piece (hex_render::hooks STRAW_PIECES) in the kit scenario, close up and from the play height,
for a run with --season winter. From the repo root, with the layout docs/checkpoints/flora-closeup/make_shots.py describes:
python3 docs/checkpoints/winter-straw/make_shots.py <layout.json>"""
import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
SUN = math.radians(34.4)
first = {}
for p in json.loads(pathlib.Path(sys.argv[1]).read_text()):
    first.setdefault(p["piece"], p)
VIEWS = {"wheat_field": (12.6, 0.6), "beach_dunegrass": (2.2, 0.4), "river_reeds": (3.2, 0.7), "reed_bed": (4.5, 0.7),
         "sedge_swamp": (3.0, 0.4), "swamp_tuft": (2.6, 0.4), "sedge_tuft": (2.2, 0.3), "tree_willow": (14.0, 4.0)}
cmds = [{"cmd": "wait", "frames": 300}]
for piece, (dist, up) in VIEWS.items():
    p = first[piece]
    for name, d, h, a in (("near", dist, 1.7, SUN), ("play", 26.0, 20.0, SUN + 0.5)):
        cmds += [{"cmd": "camera", "pos": [round(p["x"] + d * math.cos(a), 3), round(p["y"] + h, 3), round(p["z"] + d * math.sin(a), 3)],
                  "look_at": [p["x"], round(p["y"] + up, 3), p["z"]]},
                 {"cmd": "wait", "frames": 24}, {"cmd": "screenshot", "name": f"ws-{piece}-{name}"}, {"cmd": "wait", "frames": 2}]
cmds += [{"cmd": "wait", "frames": 5}, {"cmd": "exit"}]
(HERE / "kit.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in cmds) + "\n]\n")
