"""Writes town-beacon.json, the review script of the beacon in play. It stands on a town street (tile (0, 1)) at the
crossing contract's places, which `scratch_tile.py` adds to data/tiles/town_street.ron in a scratch checkout: the
crossing tile was not built yet. Run from the repo root."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
X, Z = 13.856, 24.0
B = (X + 2.65, Z - 3.62)  # the beacon on the sunny pavement; a lamp stands 3.75 east of it
SHADE = (X - 2.65, Z + 3.62)
GLOBE = 0.2 + 2.45

out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
for tile, q, r in (("town_street", 0, 1), ("road_straight", 1, 1), ("road_straight", -1, 1), ("meadow", 1, 0),
                   ("meadow", -1, 2), ("meadow", 0, 2)):
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 900}, {"cmd": "dump_state", "name": "town-beacon-state"}]


def shot(name, pos, look, wait=20):
    out.extend([{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": wait},
                {"cmd": "screenshot", "name": name}])


def from_far(d, turn=0.0, side=1):
    """A camera `d` metres from the beacon, 30 degrees up, looking along the street so no house hides it: from the
    sun's side (`side` 1, east) or the shaded side (-1)."""
    a, e = math.radians(12 + turn), math.radians(30)
    return [B[0] + side * d * math.cos(e) * math.cos(a), 1.5 + d * math.sin(e), B[1] + d * math.cos(e) * math.sin(a)]


CLOSE = ([B[0] - 1.6, 1.9, B[1] + 2.9], [B[0], 1.55, B[1]])
GLOBE_VIEW = ([B[0] - 0.55, GLOBE + 0.12, B[1] + 1.0], [B[0], GLOBE - 0.05, B[1]])
PAIR = ([B[0] - 2.6, 2.0, B[1] + 5.2], [B[0] + 1.5, 1.8, B[1]])
PLAY = ([X + 26, 17, Z + 9], [X, 0, Z - 1])
PLAY_WEST = ([X - 26, 17, Z + 9], [X, 0, Z - 1])
shot("day-play", *PLAY)
shot("day-play-west", *PLAY_WEST)
shot("day-close", *CLOSE)
shot("day-shade", [SHADE[0] - 1.6, 1.9, SHADE[1] - 2.9], [SHADE[0], 1.55, SHADE[1]])
shot("day-globe", *GLOBE_VIEW)
shot("day-foot", [B[0] - 0.7, 1.3, B[1] + 1.25], [B[0], 0.45, B[1]])
shot("day-lamp", *PAIR)
shot("day-street", [X - 9, 1.9, Z - 1.0], [X + 4, 1.7, Z + 0.4])
for d in (60, 140, 160, 260, 390, 410):
    for i in range(3):
        shot(f"far-{d}-{i}", from_far(d, 0.02 * i), [B[0], 1.5, B[1]], 20 if i == 0 else 6)
    shot(f"far-{d}-west", from_far(d, side=-1), [B[0], 1.5, B[1]])
out += [{"cmd": "set_time_of_day", "hour": 21.5}, {"cmd": "wait", "frames": 60}]
shot("night-play", *PLAY)
shot("night-lamp", *PAIR)
shot("night-close", *CLOSE)
shot("night-street", [X - 9, 1.9, Z - 1.0], [X + 4, 1.7, Z + 0.4])
shot("night-far-160", from_far(160), [B[0], 1.5, B[1]])
shot("night-far-410", from_far(410), [B[0], 1.5, B[1]])
out += [{"cmd": "set_time_of_day", "hour": 18.1}, {"cmd": "wait", "frames": 60}]
shot("dusk-lamp", *PAIR)
out += [{"cmd": "set_time_of_day", "hour": 12}, {"cmd": "set_season", "season": "winter"}, {"cmd": "wait", "frames": 240}]
shot("snow-lamp", *PAIR)
shot("snow-foot", [B[0] - 0.7, 1.3, B[1] + 1.25], [B[0], 0.45, B[1]])
out += [{"cmd": "set_season", "season": "summer"}, {"cmd": "set_weather", "rain": 1.0}, {"cmd": "wait", "frames": 900}]
shot("wet-lamp", *PAIR)
out.append({"cmd": "exit"})
(HERE / "town-beacon.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
