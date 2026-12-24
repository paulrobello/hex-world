"""Writes volcano-shots.json, the volcano's review shots (`make shots-volcano`): the volcano at (0, 3) joined to
the start meadow, ringed by Meadow and forest, a house cluster on its east side and the granite mountain
beyond for scale. Camera offsets are metres from the volcano's pivot (runtime x, y up, z).

Run (from the repo root): python3 docs/checkpoints/volcano/make_shots.py
"""

import json
import pathlib

STEP = 27.712813
CX, CZ = STEP * 1.5, 72.0  # axial (0, 3)

TILES = [
    ("meadow", 0, 1),
    ("volcano", 0, 3),
    ("meadow", -2, 3),
    ("meadow", -2, 4),
    ("meadow", -2, 5),
    ("forest", -1, 2),
    ("meadow", -1, 5),
    ("meadow", 0, 5),
    ("meadow", 1, 1),
    ("meadow", 1, 4),
    ("meadow", 2, 1),
    ("meadow", 2, 2),
    ("house_cluster", 2, 3),
    ("meadow", 3, 1),
    ("mountain", 5, 1),
]

# name: (camera offset, look-at offset). ref1 is ref-1's view, between two tongues.
VIEWS = {
    "play": ((0, 150, 120), (0, 10, 0)),
    "ref1": ((41, 78, 71), (0, 3, 0)),
    "high": ((-40, 260, 190), (15, 0, 0)),
    "low": ((58, 15, 88), (0, 12, 0)),
    "back": ((-70, 40, -30), (0, 11, 0)),
    "crater": ((11, 47, 24), (0, 23.5, 0)),
    "tongue": ((42, 9, 17), (28, 1, 0)),
    "channel": ((37, 24, 15), (13, 13, 0)),
    "seam-low": ((47, 4, 38), (20, 3, 8)),
    "scale-houses": ((100, 22, 62), (22, 9, -4)),
    "scale-mountain": ((62, 62, 165), (55, 14, -20)),
}

out = []
for tile, q, r in TILES:
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [
    {"cmd": "hover", "q": 14, "r": -14},
    {"cmd": "wait", "frames": 900},
    {"cmd": "dump_state", "name": "volcano-world-state"},
]


def shoot(name, view, settle=30):
    pos, at = VIEWS[view]
    out.extend(
        [
            {
                "cmd": "camera",
                "pos": [CX + pos[0], pos[1], CZ + pos[2]],
                "look_at": [CX + at[0], at[1], CZ + at[2]],
            },
            {"cmd": "wait", "frames": settle},
            {"cmd": "screenshot", "name": f"volcano-{name}"},
        ]
    )


for view in VIEWS:
    shoot(view, view)
# Walk mode on the meadow at a rim notch, looking up the cone.
out += [
    {"cmd": "walk", "on": True, "pointer_lock": None},
    {"cmd": "walk_to", "x": CX - 3.0, "z": CZ + 41.0, "heading": 0, "pitch": 12},
    {"cmd": "wait", "frames": 60},
    {"cmd": "screenshot", "name": "volcano-walk-foot"},
    {"cmd": "dump_state", "name": "volcano-walk-state"},
    {"cmd": "walk", "on": False, "pointer_lock": None},
    {"cmd": "wait", "frames": 10},
    {"cmd": "set_season", "season": "winter"},
    {"cmd": "wait", "frames": 30},
]
shoot("winter-low", "low", 60)
shoot("winter-crater", "crater")
out.append({"cmd": "exit"})
body = ",\n".join("  " + json.dumps(c) for c in out)
path = pathlib.Path(__file__).with_name("volcano-shots.json")
path.write_text(f"[\n{body}\n]\n")
print(path)
