"""Writes volcano-lods.json, the second script of `make shots-volcano-eruption`: the lava on each LOD of
the volcano, through a long lens so the far ones fill the frame, and low along a channel's banks, where
the rock comes nearest the lava.

Usage: python3 docs/checkpoints/volcano-eruption/volcano-lods.py
"""

from __future__ import annotations

import importlib.util
import json
import math
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("volcano_eruption", HERE / "volcano-eruption.py")
assert _spec and _spec.loader
base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(base)

# The part's LODs meet at 150 m and 400 m (`hex_render::scene::lod_range`).
DISTANCES = {"lod0": 120.0, "fade": 150.0, "lod1": 220.0, "lod2": 450.0}
LOOK_Y = 14.0
# The camera's drop below the horizon, and its bearing from the vent: between the +x channel and the next.
PITCH, BEARING = math.radians(28.0), math.radians(52.0)
# The framed height (m), the same at every distance.
FRAMED = 62.0

Command = dict[str, object]


def view(pos: tuple[float, float, float], look: tuple[float, float, float], fov: float) -> list[Command]:
    """A camera given from the vent's foot."""
    x, z = base.VENT
    return [
        {"cmd": "photo", "dof": "off", "fov": round(fov, 3)},
        {"cmd": "camera", "pos": [x + pos[0], pos[1], z + pos[2]], "look_at": [x + look[0], look[1], z + look[2]]},
        {"cmd": "wait", "frames": 60},
    ]


def script() -> list[Command]:
    out: list[Command] = [*base.place("meadow", *base.RING[0]), *base.place(base.TILE, *base.CELL)]
    for q, r in base.RING[1:]:
        out += base.place("meadow", q, r)
    out += [
        {"cmd": "wait", "frames": 600},
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        {"cmd": "toggle", "what": "photo"},
    ]
    flat = math.cos(PITCH)
    for name, d in DISTANCES.items():
        pos = (d * flat * math.cos(BEARING), LOOK_Y + d * math.sin(PITCH), d * flat * math.sin(BEARING))
        fov = max(15.0, 2.0 * math.degrees(math.atan(0.5 * FRAMED / d)))
        out += view(pos, (0.0, LOOK_Y, 0.0), fov)
        for phase, at in [("flow", 17), ("cool", 34)]:
            out += base.shot(f"{name}-{phase}", at)
    # The +x channel from beside its foot, looking up it, then across its middle.
    out += view((36.0, 9.0, 4.0), (15.0, 13.0, 0.0), 40.0) + base.shot("bank-along", 17)
    out += view((20.0, 15.0, 11.0), (14.0, 14.0, 0.0), 40.0) + base.shot("bank-across", 17)
    out += [{"cmd": "exit"}]
    return out


if __name__ == "__main__":
    path = HERE / "volcano-lods.json"
    path.write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in script()) + "\n]\n")
    print(f"{path}: {len(script())} commands")
