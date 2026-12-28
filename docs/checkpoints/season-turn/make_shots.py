"""Writes the scripts for the season change's clips: the seasons patch (`docs/checkpoints/seasons/seasons-play.json`)
and the river-mouth world (`seasons-water.json`) through a whole year. Run from the repo root.

year.json, river.json   every change eased (`turn`), a frame every 8 of the fixed 60 Hz clock, so 30 fps plays at 4x
cut.json                the same patch switched at once, for `measure.py`"""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
SRC = HERE.parent / "seasons"
STEP, TURN, REST = 8, 720, 160


def start(name):
    cmds = json.loads((SRC / name).read_text())
    return cmds[:next(i for i, c in enumerate(cmds) if c["cmd"] == "set_season")]


def year(name, camera, turn):
    out = start(name) + [{"cmd": "set_time_of_day", "hour": 12.0, "auto": False}, {"cmd": "camera", **camera},
                         {"cmd": "wait", "frames": 120},
                         # A run's first screenshot creates a pipeline: before the switch, or it counts against it.
                         {"cmd": "screenshot", "name": "before"}, {"cmd": "wait", "frames": 90}]
    n = 0
    for season in ("autumn", "winter", "spring", "summer"):
        out += [{"cmd": "set_season", "season": season, "turn": turn}]
        for _ in range((TURN + REST) // STEP if turn else 6):
            out += [{"cmd": "screenshot", "name": f"{'turn' if turn else 'cut'}-{n:03d}"}, {"cmd": "wait", "frames": STEP}]
            n += 1
        out += [{"cmd": "dump_state", "name": f"{'turn' if turn else 'cut'}-{season}-state"}]
    return out + [{"cmd": "exit"}]


PATCH = {"pos": [84, 34, 84], "look_at": [82, 2, 24]}
RIVER = {"pos": [60, 90, 120], "look_at": [60, 0, 10]}
for file, cmds in (("year.json", year("seasons-play.json", PATCH, True)),
                   ("cut.json", year("seasons-play.json", PATCH, False)),
                   ("river.json", year("seasons-water.json", RIVER, True))):
    (HERE / file).write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in cmds) + "\n]\n")
