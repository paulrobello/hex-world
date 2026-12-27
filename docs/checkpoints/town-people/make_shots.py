"""Writes town-people.json: the six townspeople on a long town street, seen by the player on foot, and a film of the
pavement in the sun (`front-000` to `-479`, 20 a second; `clip.py` makes front.mp4). Run from the repo root."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
AP, Z = 13.856, 24.0  # street tiles (q, 1): centres x = AP (2q + 1), road along +x

out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
streets = [("town_street", q, 1) for q in range(5)]
for tile, q, r in [*streets, ("road_straight", -1, 1), ("road_straight", 5, 1),
                   *(("meadow", q, 0) for q in range(1, 6)), *(("meadow", q, 2) for q in range(-1, 5))]:
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 900}, {"cmd": "walk", "on": True}, {"cmd": "wait", "frames": 60}]
X = AP * 5  # the middle tile's centre; its lamps stand 6.4 m either side, out of both views


def stand(x, z, heading, pitch):
    out.extend([{"cmd": "walk_to", "x": x, "z": z, "heading": heading, "pitch": pitch}, {"cmd": "wait", "frames": 45}])


# From the road, square on to the sunlit pavement (`side`), then beside it looking along at whoever comes (`front`).
stand(X, Z - 1.2, 0, -12)
for i in range(60):
    out += [{"cmd": "screenshot", "name": f"side-{i:02}"}, {"cmd": "wait", "frames": 50}]
stand(X + 2.5, Z - 3.4, 264, -4)
for i in range(480):
    out += [{"cmd": "screenshot", "name": f"front-{i:03}"}, {"cmd": "wait", "frames": 3}]
out += [{"cmd": "dump_state", "name": "town-people-state"}, {"cmd": "exit"}]
(HERE / "town-people.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
