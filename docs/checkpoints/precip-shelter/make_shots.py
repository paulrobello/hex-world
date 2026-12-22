#!/usr/bin/env python3
"""Writes `shelter-shots.json` (`make shots-precip-shelter`): rain and snow under a bridge deck, a
viaduct's arches and the station shelter (owner PQ4). Run: python3 make_shots.py

The world is meadow with a river row at r = 0 (road bridge at (2, 0), rail bridge at (4, 0)), the
three viaducts on their rail at r = -3 and the station at (-1, 3). Every camera is low (eye height), so
the particle box (30 m either side of the eye at High) holds the shelter and the open sky beside it.
"""

from __future__ import annotations

import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
R = 16.0


def to_world(q: int, r: int) -> tuple[float, float]:
    """`hex_core::Axial::to_world(HEX_RADIUS)`."""
    return R * math.sqrt(3) * (q + r / 2), R * 1.5 * r


# The layout: a river along r = 0 with the road bridge at (2, 0) and the rail bridge at (4, 0), the
# three viaducts at (2, -3), (6, -3) and (10, -3) on rail at deck levels 1 to 3, and the station at
# (-1, 3), all on meadow.
# The placement order the world accepts (`place` needs each cell next to the world and its edges to
# meet): found by placing whatever fits, pass by pass, against `hex_core::World`. Regenerate it by
# the same loop if the sockets change; a refused `place` shows up in the script's `dump_state`.
ORDER: list[tuple[int, int, str, int]] = [
    (-1, 0, "meadow", 0),
    (-1, 1, "meadow", 0),
    (0, -1, "meadow", 0),
    (0, 1, "meadow", 0),
    (1, -1, "meadow", 0),
    (-2, 0, "meadow", 0),
    (-2, 1, "meadow", 0),
    (-2, 2, "meadow", 0),
    (-1, -1, "meadow", 0),
    (-1, 2, "meadow", 0),
    (0, -2, "meadow", 0),
    (0, 2, "meadow", 0),
    (1, -2, "meadow", 0),
    (1, 1, "meadow", 0),
    (-3, 0, "meadow", 0),
    (-3, 1, "meadow", 0),
    (-3, 2, "meadow", 0),
    (-2, -1, "meadow", 0),
    (-1, -2, "meadow", 0),
    (1, 2, "meadow", 0),
    (-4, 0, "meadow", 0),
    (-4, 1, "meadow", 0),
    (-4, 2, "meadow", 0),
    (-3, -1, "meadow", 0),
    (-2, -2, "meadow", 0),
    (-1, -3, "meadow", 0),
    (0, -4, "meadow", 0),
    (1, -4, "meadow", 0),
    (2, -4, "meadow", 0),
    (3, -4, "meadow", 0),
    (4, -4, "meadow", 0),
    (-5, 0, "meadow", 0),
    (-5, 1, "meadow", 0),
    (-5, 2, "meadow", 0),
    (-5, 3, "meadow", 0),
    (-5, 4, "meadow", 0),
    (-5, 5, "meadow", 0),
    (-4, -1, "meadow", 0),
    (-4, 5, "meadow", 0),
    (-3, -2, "meadow", 0),
    (-3, 5, "meadow", 0),
    (-2, -3, "meadow", 0),
    (-2, 5, "meadow", 0),
    (-1, -4, "meadow", 0),
    (-1, 5, "meadow", 0),
    (0, -5, "meadow", 0),
    (0, 5, "meadow", 0),
    (1, -5, "meadow", 0),
    (1, 4, "meadow", 0),
    (2, -5, "meadow", 0),
    (3, -5, "meadow", 0),
    (4, -5, "meadow", 0),
    (5, -5, "meadow", 0),
    (5, -4, "meadow", 0),
    (-6, 0, "meadow", 0),
    (-6, 1, "meadow", 0),
    (-6, 2, "meadow", 0),
    (-6, 3, "meadow", 0),
    (-6, 4, "meadow", 0),
    (-6, 5, "meadow", 0),
    (-5, -1, "meadow", 0),
    (-4, -2, "meadow", 0),
    (-3, -3, "meadow", 0),
    (-2, -4, "meadow", 0),
    (-1, -5, "meadow", 0),
    (0, -6, "meadow", 0),
    (1, -6, "meadow", 0),
    (1, 5, "meadow", 0),
    (2, -6, "meadow", 0),
    (2, 4, "meadow", 0),
    (3, -6, "meadow", 0),
    (3, 3, "meadow", 0),
    (4, -6, "meadow", 0),
    (5, -6, "meadow", 0),
    (6, -6, "meadow", 0),
    (6, -5, "meadow", 0),
    (6, -4, "meadow", 0),
    (-7, 0, "meadow", 0),
    (-7, 1, "meadow", 0),
    (-7, 2, "meadow", 0),
    (-7, 3, "meadow", 0),
    (-7, 4, "meadow", 0),
    (-7, 5, "meadow", 0),
    (-6, -1, "meadow", 0),
    (-5, -2, "meadow", 0),
    (-4, -3, "meadow", 0),
    (-3, -4, "meadow", 0),
    (-2, -5, "meadow", 0),
    (-1, -6, "meadow", 0),
    (2, 5, "meadow", 0),
    (3, 4, "meadow", 0),
    (4, 3, "meadow", 0),
    (5, 2, "meadow", 0),
    (6, 1, "meadow", 0),
    (7, -6, "meadow", 0),
    (7, -5, "meadow", 0),
    (7, -4, "meadow", 0),
    (7, 0, "meadow", 0),
    (-8, 0, "meadow", 0),
    (-8, 1, "meadow", 0),
    (-8, 2, "meadow", 0),
    (-8, 3, "meadow", 0),
    (-8, 4, "meadow", 0),
    (-8, 5, "meadow", 0),
    (-7, -1, "meadow", 0),
    (-6, -2, "meadow", 0),
    (-5, -3, "meadow", 0),
    (-4, -4, "meadow", 0),
    (-3, -5, "meadow", 0),
    (-2, -6, "meadow", 0),
    (3, 5, "meadow", 0),
    (4, 4, "meadow", 0),
    (5, 3, "meadow", 0),
    (6, 2, "meadow", 0),
    (7, 1, "meadow", 0),
    (8, -6, "meadow", 0),
    (8, -5, "meadow", 0),
    (8, -4, "meadow", 0),
    (8, -1, "meadow", 0),
    (8, 0, "meadow", 0),
    (-9, 2, "meadow", 0),
    (-9, 3, "meadow", 0),
    (-9, 4, "meadow", 0),
    (-9, 5, "meadow", 0),
    (-7, -2, "meadow", 0),
    (-6, -3, "meadow", 0),
    (-5, -4, "meadow", 0),
    (-4, -5, "meadow", 0),
    (-3, -6, "meadow", 0),
    (4, 5, "meadow", 0),
    (5, 4, "meadow", 0),
    (6, 3, "meadow", 0),
    (7, 2, "meadow", 0),
    (8, 1, "meadow", 0),
    (9, -6, "meadow", 0),
    (9, -5, "meadow", 0),
    (9, -4, "meadow", 0),
    (9, -2, "meadow", 0),
    (9, -1, "meadow", 0),
    (9, 0, "meadow", 0),
    (-10, 4, "meadow", 0),
    (-10, 5, "meadow", 0),
    (-6, -4, "meadow", 0),
    (-5, -5, "meadow", 0),
    (-4, -6, "meadow", 0),
    (5, 5, "meadow", 0),
    (6, 4, "meadow", 0),
    (7, 3, "meadow", 0),
    (8, 2, "meadow", 0),
    (9, 1, "meadow", 0),
    (10, -6, "meadow", 0),
    (10, -5, "meadow", 0),
    (10, -4, "meadow", 0),
    (10, -2, "meadow", 0),
    (10, -1, "meadow", 0),
    (10, 0, "meadow", 0),
    (-5, -6, "meadow", 0),
    (6, 5, "meadow", 0),
    (7, 4, "meadow", 0),
    (8, 3, "meadow", 0),
    (9, 2, "meadow", 0),
    (10, 1, "meadow", 0),
    (11, -6, "meadow", 0),
    (11, -5, "meadow", 0),
    (11, -4, "meadow", 0),
    (11, -2, "meadow", 0),
    (11, -1, "meadow", 0),
    (11, 0, "meadow", 0),
    (7, 5, "meadow", 0),
    (8, 4, "meadow", 0),
    (9, 3, "meadow", 0),
    (10, 2, "meadow", 0),
    (11, 1, "meadow", 0),
    (12, -6, "meadow", 0),
    (12, -5, "meadow", 0),
    (12, -4, "meadow", 0),
    (12, -2, "meadow", 0),
    (12, -1, "meadow", 0),
    (12, 0, "meadow", 0),
    (8, 5, "meadow", 0),
    (9, 4, "meadow", 0),
    (10, 3, "meadow", 0),
    (11, 2, "meadow", 0),
    (12, 1, "meadow", 0),
    (13, -6, "meadow", 0),
    (13, -5, "meadow", 0),
    (13, -4, "meadow", 0),
    (13, -3, "meadow", 0),
    (13, -2, "meadow", 0),
    (13, -1, "meadow", 0),
    (13, 0, "meadow", 0),
    (9, 5, "meadow", 0),
    (10, 4, "meadow", 0),
    (11, 3, "meadow", 0),
    (12, 2, "meadow", 0),
    (13, 1, "meadow", 0),
    (14, -6, "meadow", 0),
    (14, -5, "meadow", 0),
    (14, -4, "meadow", 0),
    (14, -3, "meadow", 0),
    (14, -2, "meadow", 0),
    (14, -1, "meadow", 0),
    (14, 0, "meadow", 0),
    (10, 5, "meadow", 0),
    (11, 4, "meadow", 0),
    (12, 3, "meadow", 0),
    (13, 2, "meadow", 0),
    (14, 1, "meadow", 0),
    (15, -6, "meadow", 0),
    (15, -5, "meadow", 0),
    (15, -4, "meadow", 0),
    (15, -3, "meadow", 0),
    (15, -2, "meadow", 0),
    (15, -1, "meadow", 0),
    (11, 5, "meadow", 0),
    (12, 4, "meadow", 0),
    (13, 3, "meadow", 0),
    (16, -6, "meadow", 0),
    (16, -5, "meadow", 0),
    (16, -4, "meadow", 0),
    (16, -3, "meadow", 0),
    (12, 5, "meadow", 0),
    (17, -6, "meadow", 0),
    (17, -5, "meadow", 0),
    (1, 0, "river_spring", 0),
    (2, 0, "river_road_bridge", 0),
    (3, 0, "river_straight", 0),
    (4, 0, "river_rail_bridge", 0),
    (5, 0, "river_straight", 0),
    (2, 1, "road_straight", 0),
    (2, -1, "road_straight", 0),
    (4, 1, "rail_straight", 0),
    (4, -1, "rail_straight", 0),
    (1, -3, "rail_straight", 1),
    (3, -3, "rail_straight", 1),
    (2, -3, "rail_viaduct_l1", 0),
    (5, -3, "rail_straight", 2),
    (7, -3, "rail_straight", 2),
    (6, -3, "rail_viaduct_l2", 0),
    (9, -3, "rail_straight", 3),
    (11, -3, "rail_straight", 3),
    (10, -3, "rail_viaduct_l3", 0),
    (-3, 3, "rail_straight", 0),
    (-2, 3, "rail_straight", 0),
    (-1, 3, "rail_station", 0),
    (0, 3, "rail_straight", 0),
    (1, 3, "rail_straight", 0),
    (3, -2, "meadow", 0),
    (3, -1, "meadow", 0),
    (-4, 4, "meadow", 0),
    (-3, 4, "meadow", 0),
    (-2, 4, "meadow", 0),
    (-1, 4, "meadow", 0),
    (0, 4, "meadow", 0),
    (3, 1, "meadow", 0),
    (3, 2, "meadow", 0),
    (5, -2, "meadow", 0),
    (5, -1, "meadow", 0),
    (5, 1, "meadow", 0),
    (6, -2, "meadow", 0),
    (6, -1, "meadow", 0),
    (7, -2, "meadow", 0),
    (7, -1, "meadow", 0),
    (8, -2, "meadow", 0),
]


def build() -> list[dict]:
    s: list[dict] = []
    for q, r, tile, level in ORDER:
        s += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r, "level": level}]
    return s


def cam(pos: list[float], at: list[float]) -> dict:
    return {"cmd": "camera", "pos": [round(v, 2) for v in pos], "look_at": [round(v, 2) for v in at]}


def view(name: str, cell: tuple[int, int], pos: tuple[float, float, float], at: tuple[float, float, float]) -> tuple[str, dict]:
    x, z = to_world(*cell)
    return name, cam([x + pos[0], pos[1], z + pos[2]], [x + at[0], at[1], z + at[2]])


VIEWS = [
    view("road-bridge", (2, 0), (-16, 2.2, 0), (0, -0.4, 0)),
    view("rail-bridge", (4, 0), (-14, 2.2, 0), (0, -0.4, 0)),
    view("viaduct-l1", (2, -3), (0, 1.8, 11), (0, 1.8, 0)),
    view("viaduct-l2", (6, -3), (0, 1.8, 11), (0, 5.5, 0)),
    view("viaduct-l3", (10, -3), (0, 2.0, 12), (0, 9.0, 0)),
    view("station", (-1, 3), (11, 3.1, -4.8), (-10, 2.6, -3.4)),
]


def shot(name: str, frames: int = 150) -> list[dict]:
    return [{"cmd": "wait", "frames": frames}, {"cmd": "screenshot", "name": name}]


def weather(**kw: float | bool) -> dict:
    return {"cmd": "set_weather", "wind": [0, 0], "cover": 0.0, "offset": [0, 0], **kw}


def script() -> list[dict]:
    s = build()
    s += [{"cmd": "hover", "q": 30, "r": -30}, {"cmd": "toggle", "what": "photo"},
          {"cmd": "photo", "dof": "off", "pause_agents": False},
          {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
          weather(rain=0, snow=0, wetness=0), {"cmd": "wait", "frames": 600},
          {"cmd": "dump_state", "name": "shelter-world-state"}]
    for name, c in VIEWS:
        s += [c, *shot(f"shelter-{name}-clear", 60)]
    s.append(weather(rain=1.0, wetness=1.0))
    for name, c in VIEWS:
        s += [c, *shot(f"shelter-{name}-rain")]
    s += [{"cmd": "set_season", "season": "winter"}, weather(rain=0, snow=1.0, snow_lying=1.0),
          {"cmd": "wait", "frames": 300}]
    for name, c in VIEWS:
        s += [c, *shot(f"shelter-{name}-snow")]
    s += [{"cmd": "dump_state", "name": "shelter-snow-state"}, {"cmd": "exit"}]
    return s


def perf_world() -> list[dict]:
    """The world alone (no shots), for `e2e/perf-precip-native.mjs` with `PRECIP_BUILD`."""
    return [*build(), {"cmd": "hover", "q": 30, "r": -30}, {"cmd": "wait", "frames": 600}]


if __name__ == "__main__":
    (HERE / "shelter-perf-world.json").write_text(json.dumps(perf_world()) + "\n")
    out = script()
    (HERE / "shelter-shots.json").write_text(json.dumps(out, indent=1) + "\n")
    print(f"wrote shelter-shots.json: {len(out)} commands")
