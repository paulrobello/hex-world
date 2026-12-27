"""Writes the review scripts of the town variants, run on a scratch copy whose town_street tile had one row,
each variant beside its original on the sunlit north side (`shops.json`, `houses.json`), and on the tile as it will
ship, with the `hero_variants` lines of handback/ applied (`street.json`). Run from the repo root."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
AP, Z = 13.856, 24.0


def x(q):
    return 2 * AP * (q + 0.5)


def script(name, streets, shots, night=()):
    out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
    for q in streets:
        out += [{"cmd": "select_tile", "id": "town_street"}, {"cmd": "place", "q": q, "r": 1}]
    for q in (-1, 0, 1, 2):
        out += [{"cmd": "select_tile", "id": "meadow"}, {"cmd": "place", "q": q, "r": 2}]
    out += [{"cmd": "wait", "frames": 900}, {"cmd": "toggle", "what": "photo"},
            {"cmd": "photo", "dof": "off", "pause_agents": False}]

    def shoot(rows):
        for n, pos, look in rows:
            out.extend([{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": 20},
                        {"cmd": "screenshot", "name": n}])
    shoot(shots)
    if night:
        out.extend([{"cmd": "set_time_of_day", "hour": 21.5}, {"cmd": "wait", "frames": 60}])
        shoot(night)
    out.append({"cmd": "exit"})
    (HERE / f"{name}.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")


c, w = x(0), Z - 5.65  # the tile's centre and the north side's front walls
script("shops", (0,), [
    ("shops-row", [c, 4.6, w + 15.0], [c, 3.9, w]),
    ("shops-sage", [c - 4.4, 1.7, w + 4.6], [c - 5.45, 1.9, w]),
    ("shops-cream", [c + 4.4, 1.7, w + 4.6], [c + 5.45, 1.9, w]),
    ("shops-sage-eye", [c - 2.6, 1.7, w + 8.0], [c - 5.45, 3.7, w]),
    ("shops-cream-eye", [c + 2.6, 1.7, w + 8.0], [c + 5.45, 3.7, w]),
    ("shops-backs", [c + 13.0, 8.0, w - 19.0], [c, 3.0, w - 3.0]),
    ("shops-lod1", [c, 60.0, w + 170.0], [c, 2.0, w]),
], [("shops-night", [c, 4.6, w + 15.0], [c, 3.9, w])])
script("houses", (0,), [
    ("houses-row", [c, 4.6, w + 15.0], [c, 4.4, w]),
    ("houses-mirror-eye", [c + 2.6, 1.7, w + 6.5], [c + 3.45, 3.0, w]),
    ("houses-mirror-stack", [c - 5.0, 6.0, w + 9.0], [c + 2.0, 4.0, w - 2.0]),
    ("houses-backs", [c + 13.0, 8.0, w - 19.0], [c, 3.0, w - 3.0]),
], [("houses-night", [c, 4.6, w + 15.0], [c, 4.4, w])])
script("street", (0, 1, 2, -1), [
    ("street-play", [x(0.5), 34, Z + 44], [x(0.5), 1, Z]),
    ("street-north", [x(0.5), 12, Z + 30], [x(0.5), 3, Z - 8]),
    ("street-road", [x(-1) - 12, 3.0, Z + 1.5], [x(1), 2.6, Z - 2]),
], [("street-night", [x(-1) - 12, 6.0, Z + 1.0], [x(1), 2, Z - 3])])
