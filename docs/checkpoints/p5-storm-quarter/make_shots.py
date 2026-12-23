#!/usr/bin/env python3
"""Writes the quarter-resolution storm cloud review scripts (owner SBQ3 O1), run once per tree.

`storm-quarter.json`: clear, a storm (lightning off), cover 0.85 and cover 0.6 at noon from the
horizon camera and the play camera, both `docs/checkpoints/p5-precip/make_shots.py`'s, and from a
camera looking up at the clouds (`sky`), then the horizon again after a 2x photo export, which sizes
the cloud target up and back (`sq-horizon-resized`).
`storm-quarter-motion.json`: eight consecutive frames of the horizon camera panning
(`sq-pan-00` to `-07`) and eight of the clouds drifting past a still camera (`sq-drift-00` to `-07`).
A held capture rests the scene for 64 frames after it, which would settle the antialiasing, so each
frame is reached through its own run of RUN_UP moving frames and shows the picture in motion.
Usage: python3 make_shots.py
"""

from __future__ import annotations

import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "p5-precip"))
import make_shots as ms  # noqa: E402

SKY = {
    "cmd": "camera",
    "pos": ms.HORIZON["pos"],
    "look_at": [ms.HORIZON["look_at"][0], 50.0, ms.HORIZON["look_at"][2]],
}
STORM = ms.weather(**{**ms.CLEAR, "storm": 1.0, "wetness": 1.0}, lightning=False)
# About 0.7 pixels of a 1280-wide frame per step, so an edge crosses the target's texels a fraction
# at a time.
PAN_DEG = 0.04
DRIFT_M = 0.4
RUN_UP = 16


def cover(c: float, offset: float = 0.0) -> dict:
    return ms.weather(**ms.CLEAR, cover=c, offset=[offset, 0])


def start() -> list[dict]:
    return [
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        cover(0.0),
        {"cmd": "wait", "frames": 300},
    ]


def stills() -> list[dict]:
    s = start()
    cams = (("horizon", ms.HORIZON), ("play", ms.PLAY_TOWN), ("sky", SKY))
    for name, w in (
        ("clear", cover(0.0)),
        ("storm", STORM),
        ("c85", cover(0.85)),
        ("c60", cover(0.6)),
    ):
        s.append(w)
        for cam, at in cams:
            s += [at, *ms.shot(f"sq-{cam}-{name}", 120)]
    s += [
        cover(0.85),
        ms.HORIZON,
        {"cmd": "wait", "frames": 60},
        {"cmd": "photo_export", "scale": 2, "name": "sq-export-2x"},
        {"cmd": "wait", "frames": 120},
        cover(0.85, 60.0),
        *ms.shot("sq-horizon-resized", 120),
        {"cmd": "exit"},
    ]
    return s


def pan(i: int) -> dict:
    (x, y, z), (ax, ay, az) = ms.HORIZON["pos"], ms.HORIZON["look_at"]
    a = math.radians(PAN_DEG * i)
    dx, dz = ax - x, az - z
    at = [
        x + dx * math.cos(a) - dz * math.sin(a),
        ay,
        z + dx * math.sin(a) + dz * math.cos(a),
    ]
    return {"cmd": "camera", "pos": [x, y, z], "look_at": [round(v, 4) for v in at]}


def motion() -> list[dict]:
    s = [*start(), cover(0.85), ms.HORIZON, {"cmd": "wait", "frames": 120}]
    for i in range(8):
        s += [pan(k) for k in range(i - RUN_UP, i + 1)] + [
            {"cmd": "screenshot", "name": f"sq-pan-{i:02d}"}
        ]
    s += [ms.HORIZON, {"cmd": "wait", "frames": 60}]
    for i in range(8):
        s += [cover(0.85, DRIFT_M * k) for k in range(i - RUN_UP, i + 1)]
        s.append({"cmd": "screenshot", "name": f"sq-drift-{i:02d}"})
    return [*s, {"cmd": "exit"}]


def clear() -> list[dict]:
    """The clear-sky identity check: the three cameras with the agents paused, so nothing in the
    frame depends on when a load finished."""
    s = [
        {"cmd": "toggle", "what": "photo"},
        {"cmd": "photo", "dof": "off", "pause_agents": True},
        *start(),
    ]
    for cam, at in (("horizon", ms.HORIZON), ("play", ms.PLAY_TOWN), ("sky", SKY)):
        s += [at, *ms.shot(f"sq-still-{cam}-clear", 120)]
    return [*s, {"cmd": "exit"}]


def onset() -> list[dict]:
    """The first frames clouds show in: the cover goes from clear to 0.85 and the shot is taken 0, 1, 2
    and 4 frames later, when the target is new and the sky may not have it bound yet."""
    s = [
        {"cmd": "toggle", "what": "photo"},
        {"cmd": "photo", "dof": "off", "pause_agents": True},
        *start(),
        ms.HORIZON,
    ]
    for n in (0, 1, 2, 4):
        s += [cover(0.0), {"cmd": "wait", "frames": 60}, cover(0.85)]
        s += [{"cmd": "wait", "frames": n - 1}] if n else []
        s.append({"cmd": "screenshot", "name": f"sq-onset-{n}"})
    return [*s, {"cmd": "exit"}]


if __name__ == "__main__":
    for name, script in (
        ("storm-quarter.json", stills()),
        ("storm-quarter-motion.json", motion()),
        ("storm-quarter-clear.json", clear()),
        ("storm-quarter-onset.json", onset()),
    ):
        (HERE / name).write_text(json.dumps(script, indent=1) + "\n")
        print(f"wrote {name}: {len(script)} commands")
