"""Writes town-street.json, the review script of the town street in play (docs/kit/town-contract.md): two town
streets in a row at (0, 1) and (1, 1), a country road east of them, meadows round. Run from the repo root."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
AP = 13.856
# The street runs along +x through edges 0 and 3: tile (q, 1) stands at x = 2 AP (q + 0.5), z = 24.
Z = 24.0


def x(q):
    return 2 * AP * (q + 0.5)


out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
for q, tile in ((0, "town_street"), (1, "town_street"), (2, "road_straight"), (-1, "road_straight")):
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": 1}]
for q, r in ((1, 0), (2, 0), (-1, 2), (0, 2), (1, 2)):
    out += [{"cmd": "select_tile", "id": "meadow"}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 900}, {"cmd": "dump_state", "name": "town-street-state"}]


def shot(name, pos, look, wait=20):
    out.extend([{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": wait},
                {"cmd": "screenshot", "name": name}])


shot("town-play", [x(0.5), 34, Z + 44], [x(0.5), 1, Z])
shot("town-close", [x(0) - 12, 11, Z + 20], [x(0) + 1, 2, Z - 2])
shot("town-seam", [x(0.5) - 3, 7, Z + 9], [x(0.5), 0, Z])
shot("town-end", [x(1) + 16, 6, Z + 9], [x(1) + 9, 0, Z])
shot("town-pavement", [x(0) - 9, 1.9, Z - 4.6], [x(1), 1.6, Z - 4.6])
shot("town-road", [x(0) - 13, 1.9, Z + 0.5], [x(1), 2.4, Z])
shot("town-far", [x(0.5) - 60, 90, Z + 110], [x(0.5), 0, Z])
out += [{"cmd": "set_time_of_day", "hour": 21.5}, {"cmd": "wait", "frames": 60}]
shot("town-night", [x(0) - 12, 6, Z + 1.0], [x(1), 2, Z - 3])
out.append({"cmd": "exit"})
(HERE / "town-street.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
