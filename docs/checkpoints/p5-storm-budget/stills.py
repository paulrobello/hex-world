#!/usr/bin/env python3
"""Storm budget variant stills (owner PFQ4): writes `variant-stills.json`, one script that shoots a
storm (lightning off) and clouds 0.85 at the play camera and the horizon camera, plus the overcast
0.6 sky at the horizon. Run once per variant with `HEXW_SKY_TUNE` set (the base binary for `main`),
and once with a negative divisor for the sky-pixel mask (`mask` shots are flat magenta where the
sky layer draws). Usage: python3 stills.py
"""

from __future__ import annotations

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "p5-precip"))
import make_shots as ms  # noqa: E402


def script() -> list[dict]:
    storm = ms.weather(**{**ms.CLEAR, "storm": 1.0, "wetness": 1.0}, lightning=False)
    c85 = ms.weather(**ms.CLEAR, cover=0.85, offset=[0, 0])
    c60 = ms.weather(**ms.CLEAR, cover=0.6, offset=[0, 0])
    return [
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        ms.weather(**ms.CLEAR, cover=0.0, offset=[0, 0]),
        {"cmd": "wait", "frames": 300},
        storm,
        ms.PLAY_TOWN, *ms.shot("sv-play-storm", 120),
        ms.HORIZON, *ms.shot("sv-horizon-storm"),
        c85,
        ms.PLAY_TOWN, *ms.shot("sv-play-c85", 120),
        ms.HORIZON, *ms.shot("sv-horizon-c85"),
        c60,
        ms.HORIZON, *ms.shot("sv-horizon-c60", 120),
        {"cmd": "exit"},
    ]


if __name__ == "__main__":
    (HERE / "variant-stills.json").write_text(json.dumps(script(), indent=1) + "\n")
    print("wrote variant-stills.json")
