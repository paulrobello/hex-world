#!/usr/bin/env python3
"""Writes `mask-shots.json` (`make shots-precip-shelter-mask`): lying snow, wet ground and rain rings
fade out under the shelter boxes (owner PSQ1 O1). Run: python3 make_shots.py

The world and the views are `docs/checkpoints/precip-shelter/make_shots.py`'s (the road and rail
bridges on the river at r = 0, the three viaducts at r = -3, the station at (-1, 3)), plus
`station-eaves` (along the shelter's long side, where its eaves overhang the platform) and
`road-bridge-low`: an eye in the river channel just above the water, looking under the road bridge's
deck, so the rain rings on the water under it and beside it share the frame. Each view is shot clear
(summer), in rain 1.0 with full wetness, and in winter with snow falling and snow lying 1.0. The same
script runs on the build before the mask (`*-before`) and after it (`measure.py` compares them).
"""

from __future__ import annotations

import importlib.util
import json
import pathlib

HERE = pathlib.Path(__file__).parent
_SPEC = importlib.util.spec_from_file_location("shelter_shots", HERE.parent / "precip-shelter" / "make_shots.py")
shelter = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(shelter)

VIEWS = [
    shelter.view("station", (-1, 3), (11, 3.1, -4.8), (-10, 2.6, -3.4)),
    # The shelter's long side from the platform past its gable end (off the rail, where trains stop):
    # its eaves overhang the walls by 0.45 m (walls at z = -5 +- 1.4, roof at +- 1.85, platform at
    # 1.38 m), the strip the mask keeps bare.
    shelter.view("station-eaves", (-1, 3), (5.5, 3.2, -2.3), (-1.0, 1.45, -3.4)),
    shelter.view("viaduct-l1", (2, -3), (0, 1.8, 11), (0, 1.8, 0)),
    shelter.view("road-bridge", (2, 0), (-16, 2.2, 0), (0, -0.4, 0)),
    shelter.view("road-bridge-low", (2, 0), (-9, -0.6, 0), (0, -1.3, 0)),
    shelter.view("rail-bridge", (4, 0), (-14, 2.2, 0), (0, -0.4, 0)),
]


def script() -> list[dict]:
    s = shelter.build()
    s += [{"cmd": "hover", "q": 30, "r": -30}, {"cmd": "toggle", "what": "photo"},
          {"cmd": "photo", "dof": "off", "pause_agents": False},
          {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
          shelter.weather(rain=0, snow=0, wetness=0), {"cmd": "wait", "frames": 600},
          {"cmd": "dump_state", "name": "mask-world-state"}]
    for name, c in VIEWS:
        s += [c, *shelter.shot(f"mask-{name}-clear", 60)]
    s.append(shelter.weather(rain=1.0, wetness=1.0))
    for name, c in VIEWS:
        s += [c, *shelter.shot(f"mask-{name}-rain")]
    s += [{"cmd": "set_season", "season": "winter"}, shelter.weather(rain=0, snow=1.0, snow_lying=1.0),
          {"cmd": "wait", "frames": 300}]
    for name, c in VIEWS:
        s += [c, *shelter.shot(f"mask-{name}-snow")]
    s += [{"cmd": "dump_state", "name": "mask-snow-state"}, {"cmd": "exit"}]
    return s


if __name__ == "__main__":
    out = script()
    (HERE / "mask-shots.json").write_text(json.dumps(out, indent=1) + "\n")
    print(f"wrote mask-shots.json: {len(out)} commands")
