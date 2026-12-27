"""Writes town-walk.json: a townsperson walking a town street's pavement, seen by the player on foot. The player
stands in the way until the people behind have queued up, so where everyone sets off from is known, then steps
into the road and films them. `clip.py` turns the frames into side.mp4 and front.mp4. Run from the repo root."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
AP, Z = 13.856, 24.0  # the street tile (0, 1): centre (AP, Z), its road along +x
LANE = Z - 4.2  # the north pavement's kerb lane, walked toward -x
FRAMES = 100  # 30 a second

out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
for tile, q, r in (("town_street", 0, 1), ("town_street", 1, 1), ("road_straight", 2, 1), ("road_straight", -1, 1),
                   ("meadow", 1, 0), ("meadow", 2, 0), ("meadow", -1, 2), ("meadow", 0, 2), ("meadow", 1, 2)):
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 600}, {"cmd": "walk", "on": True}, {"cmd": "wait", "frames": 60}]


def stand(x, z, heading, pitch, wait):
    out.extend([{"cmd": "walk_to", "x": x, "z": z, "heading": heading, "pitch": pitch}, {"cmd": "wait", "frames": wait}])


def film(name):
    for i in range(FRAMES):
        out.extend([{"cmd": "screenshot", "name": f"{name}-{i:03}"}, {"cmd": "wait", "frames": 2}])


gate = AP + 4.0
stand(gate, LANE, 90, 0, 3000)
out += [{"cmd": "dump_state", "name": "town-walk-queue"}]
stand(gate - 1.2, Z - 1.0, 0, -14, 1)
film("side")
# The shop side is walked the other way, toward the sun: faces in the light.
gate = AP - 4.0
stand(gate, Z - 4.9, 270, 0, 3000)
out.append({"cmd": "screenshot", "name": "person-meets-player"})
stand(gate + 6.5, Z - 3.6, 262, -4, 1)
film("front")
out.append({"cmd": "exit"})
(HERE / "town-walk.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
