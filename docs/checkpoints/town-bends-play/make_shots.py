"""Writes town-bends.json: a street from a junction round a wide bend and a sharp bend, from above, on foot and at
night, with the state dumps that show people walking round both. Run from the repo root."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
R = 16.0


def turned(q, r):
    """The cell turned 240 degrees about the start meadow, so the outer fronts of both bends face the sun."""
    for _ in range(4):
        q, r = -r, q + r
    return q, r


def at(q, r):
    q, r = turned(q, r)
    return R * math.sqrt(3) * (q + r / 2), R * 1.5 * r


out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
# In this order each road tile has one legal rotation: the meadows beside it close every other edge. The road runs
# from the junction (-1, 2) round the wide bend, then round the sharp bend and back (before the turn below: east,
# north-east, west).
for tile, q, r in (("meadow", 0, 1), ("meadow", 1, 1), ("town_street", 0, 2), ("meadow", 0, 3), ("meadow", 1, 3),
                   ("town_bend_120", 1, 2), ("town_street", 2, 1), ("meadow", 2, 2), ("meadow", 3, 1),
                   ("town_bend_60", 3, 0), ("town_street", 2, 0), ("town_junction", -1, 2), ("meadow", -1, 3),
                   ("meadow", 4, 0), ("meadow", 4, -1), ("meadow", 3, -1), ("meadow", 2, -1)):
    q, r = turned(q, r)
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 900}, {"cmd": "dump_state", "name": "town-bends-state"}]


def shot(name, pos, look, wait=20):
    out.extend([{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": wait},
                {"cmd": "screenshot", "name": name}])


W, S = at(1, 2), at(3, 0)
M = ((W[0] + S[0]) / 2, (W[1] + S[1]) / 2)
shot("bends-play", [M[0] + 10, 78, M[1] + 74], [M[0], 0, M[1]])
for name, (x, z) in (("wide", W), ("sharp", S)):
    shot(f"{name}-close", [x + 14, 17, z + 20], [x, 1, z])
    shot(f"{name}-back", [x - 14, 17, z - 20], [x, 1, z])
    shot(f"{name}-top", [x, 46, z + 0.5], [x, 0, z])


def toward(cell, deg, r, y):
    """The point `r` m from a tile's centre at `deg` in the map plane (0 is +x, 90 is +z)."""
    a = math.radians(deg)
    return [cell[0] + r * math.cos(a), y, cell[1] + r * math.sin(a)]


# The insides of the bends: wide toward 120 degrees, sharp toward 30.
shot("wide-fronts", toward(W, 120, 7, 3.4), toward(W, 300, 5, 2.6))
shot("wide-eye", toward(W, 172, 12, 1.9), toward(W, 320, 4, 1.8))
shot("sharp-fronts", toward(S, 42, 13, 4.5), toward(S, 210, 4, 2.4))
shot("sharp-eye", toward(S, 58, 11.5, 1.9), toward(S, 225, 5, 1.9))
for name, pos, look in (("wide", toward(W, 180, 15, 7), toward(W, 320, 2, 0.5)),
                        ("sharp", toward(S, 38, 17, 9), toward(S, 30, 1, 0.5))):
    out += [{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": 20}]
    for i in range(180):
        out += [{"cmd": "screenshot", "name": f"{name}-walk-{i:03d}"}, {"cmd": "wait", "frames": 2}]
out += [{"cmd": "wait", "frames": 1200}, {"cmd": "dump_state", "name": "town-bends-late"},
        {"cmd": "set_time_of_day", "hour": 21.0}, {"cmd": "wait", "frames": 90}]
shot("bends-night", [M[0] + 8, 50, M[1] + 52], [M[0], 0, M[1]])
out += [{"cmd": "exit"}]
(HERE / "town-bends.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
