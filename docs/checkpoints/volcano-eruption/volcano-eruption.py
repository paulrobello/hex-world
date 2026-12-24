"""Writes volcano-eruption.json, the shot script of `make shots-volcano-eruption`: one volcano ringed by
meadow, held at fixed seconds of its eruption with `erupt` (`at`, `hold`), so the eruption in every frame replays.

Usage: python3 docs/checkpoints/volcano-eruption/volcano-eruption.py
"""

from __future__ import annotations

import json
import pathlib

TILE = "volcano"
CELL = (0, 3)
VENT = (41.569, 72.0)
RING = [(0, 1), (-2, 3), (-2, 4), (-2, 5), (-1, 2), (-1, 5), (0, 5), (1, 1), (1, 4), (2, 1), (2, 2), (2, 3), (3, 1)]

Command = dict[str, object]


def camera(dx: float, y: float, dz: float, look_y: float, wait: int = 40) -> list[Command]:
    """The camera at (dx, y, dz) from the vent's foot, looking at `look_y` on its axis."""
    x, z = VENT
    return [
        {"cmd": "camera", "pos": [x + dx, y, z + dz], "look_at": [x, look_y, z]},
        {"cmd": "wait", "frames": wait},
    ]


def shot(name: str, at: float) -> list[Command]:
    """The volcano held at second `at` of its eruption (past its end: at rest)."""
    return [
        {"cmd": "erupt", "q": CELL[0], "r": CELL[1], "at": at, "hold": True},
        {"cmd": "wait", "frames": 24},
        {"cmd": "screenshot", "name": f"volcano-{name}"},
    ]


def place(tile: str, q: int, r: int) -> list[Command]:
    return [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]


def script() -> list[Command]:
    out: list[Command] = [*place("meadow", *RING[0]), *place(TILE, *CELL)]
    for q, r in RING[1:]:
        out += place("forest" if (q, r) == (-1, 2) else "meadow", q, r)
    out += [
        # The bulldoze tool pointed at nothing: no slot outlines cross the frames.
        {"cmd": "set_tool", "mode": "bulldoze"},
        {"cmd": "hover", "q": 14, "r": -14},
        {"cmd": "wait", "frames": 600},
    ]
    for when, hour in [("noon", 12.0), ("night", 23.0)]:
        out += [{"cmd": "set_time_of_day", "hour": hour, "auto": False}]
        # The lowest view of ref-3: the whole tile with the column over it.
        out += camera(14, 74, 138, 34, 120)
        for name, at in [("rest", 99), ("rumble", 3.4), ("burst", 5.6), ("flow", 11), ("cool", 30), ("ember", 55)]:
            out += shot(f"{name}-{when}", at)
        out += camera(22, 44, 38, 17)
        for name, at in [("rest", 99), ("burst", 5.6), ("flow", 13), ("cool", 34)]:
            out += shot(f"{name}-close-{when}", at)
        # Down into the crater.
        out += camera(5, 56, 21, 21)
        for name, at in [("rest", 99), ("rumble", 3.4), ("flow", 10), ("cool", 34)]:
            out += shot(f"{name}-crater-{when}", at)
    out += [{"cmd": "set_time_of_day", "hour": 12.0, "auto": False}]
    out += camera(0, 150, 170, 18, 60) + shot("play-distance", 9)
    out += [{"cmd": "set_reduced_motion", "on": True}]
    out += camera(14, 74, 138, 34, 60) + shot("reduced-motion", 14)
    out += [{"cmd": "dump_state", "name": "volcano-eruption-state"}, {"cmd": "exit"}]
    return out


if __name__ == "__main__":
    path = pathlib.Path(__file__).with_name("volcano-eruption.json")
    path.write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in script()) + "\n]\n")
    print(f"{path}: {len(script())} commands")
