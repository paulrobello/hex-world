"""Writes closeup-play.json: the ground, water, vehicles, buildings and scatter of real play worlds from a standing
person's eye, with the runtime grass, water and paint the kit scenario leaves out. Run from the repo root."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
EYE = 1.7


def at(q, r, dx=0.0, dz=0.0):
    return 16 * math.sqrt(3) * (q + r / 2) + dx, 24.0 * r + dz


def tiles(*rows):
    out = []
    for tile, *cells in rows:
        out.append({"cmd": "select_tile", "id": tile})
        out += [{"cmd": "place", "q": q, "r": r} for q, r in cells]
    return out


def look(name, eye, aim, ground=0.0, up=0.6):
    return [{"cmd": "camera", "pos": [round(eye[0], 2), ground + EYE, round(eye[1], 2)], "look_at": [round(aim[0], 2), up, round(aim[1], 2)]},
            {"cmd": "wait", "frames": 45}, {"cmd": "screenshot", "name": f"cp-{name}"}, {"cmd": "wait", "frames": 2}]


def scene(setup, *views):
    # An eye by the ground before the wait, so the grass and near scatter build where the pictures are taken.
    return [{"cmd": "new_world"}, {"cmd": "wait", "frames": 20}, *setup, {"cmd": "hover", "q": 16, "r": -14},
            {"cmd": "set_time_of_day", "hour": 13.0, "auto": False}, {"cmd": "wait", "frames": 420}, *[c for v in views for c in v]]


out = []
# Rivers: two banks of one river, 125 m apart along it, then the mouth.
out += [{"cmd": "load", "path": "docs/checkpoints/boats-play/boats.hexworld"}, {"cmd": "wait", "frames": 30}, {"cmd": "hover", "q": 30, "r": -30},
        {"cmd": "set_time_of_day", "hour": 13.0, "auto": False}, {"cmd": "wait", "frames": 420}]
for n, q in (("near", 0), ("far", 4)):
    x, z = at(q, 1)
    out += look(f"river-bank-{n}", (x - 6, z - 7.5), (x + 1, z - 3.2), up=-0.8)
    out += look(f"river-across-{n}", (x + 3, z - 6.5), (x - 2, z + 4), up=-1.0)
out += look("bridge", at(2, 1, -8, -6.5), at(2, 1, 0, 1), up=-0.4)
out += look("river-mouth", at(5, 1, -4, -8), at(5, 1, 6, 0), up=-1.2)
# A farm, wheat and a windmill in the runtime grass.
out += scene(tiles(("farm", (1, 0)), ("wheat_field", (0, 1)), ("windmill", (-1, 1)), ("oak", (-1, 0)), ("meadow", (0, -1), (1, -1), (1, 1))),
             look("meadow", at(0, 0, -5, 6), at(0, 0, 2, -2), up=0.2), look("wheat-edge", at(0, 1, 0, -13.2), at(0, 1, 1, -6), up=0.6),
             look("wheat-side", at(0, 1, -13, -3), at(0, 1, -6, 0), up=0.6), look("farm", at(1, 0, -9, 9), at(1, 0, 0, 0), up=1.2),
             look("windmill", at(-1, 1, 7, 8), at(-1, 1, 0, 0), up=3.0), look("oak", at(-1, 0, 6, 6), at(-1, 0, 0, 0), up=2.0))
# The railway, with painted stock.
out += scene(tiles(("rail_straight", (1, 0), (-1, 0)), ("rail_station", (2, 0), (-2, 0)), ("rail_straight", (3, 0), (-3, 0)), ("meadow", (0, 1), (1, -1), (1, 1))),
             look("rail-track", at(1, 0, -5, 5), at(1, 0, 2, 0), up=0.2), look("station", at(2, 0, -7, 7), at(2, 0, 1, -2), up=1.4),
             look("station-platform", at(2, 0, -6, -4), at(2, 0, 3, -5), up=1.2))
# Homes, traffic and the factory.
out += scene(tiles(("road_straight", (1, -1)), ("factory", (2, -1)), ("bakery", (3, -1)), ("road_straight", (4, -1)), ("house_cluster", (5, -1)), ("house_cluster", (0, -1)), ("meadow", (2, -2), (1, 0), (2, 0))),
             look("factory-front", (35, -21.5), (38, -29.3), up=2.5), look("factory-yard", (47.5, -25), (44, -31.5), up=1.4),
             look("road", at(1, -1, -4, 5), at(1, -1, 3, 0), up=0.1), look("car-parked", at(5, -1, -6, 5), at(5, -1, 2, -4), up=0.8),
             look("car-parked-b", at(0, -1, 6, 5), at(0, -1, -2, -4), up=0.8))
# A town street.
out += scene(tiles(("town_street", (0, 1), (1, 1)), ("road_straight", (2, 1), (-1, 1)), ("meadow", (1, 0), (2, 0), (-1, 2), (0, 2), (1, 2))),
             look("town-shop", at(0, 1, 1, -1), at(0, 1, 4, -5), up=1.5), look("town-house", at(0, 1, -1, 1), at(0, 1, -3.1, -5), up=1.5),
             look("town-pavement", at(1, 1, -6, -3.6), at(1, 1, 3, -3.9), up=1.0), look("town-people", at(1, 1, 6, 4.1), at(1, 1, -4, 4.1), up=1.0))
# The harbour, the lighthouse, the beach and the sea.
out += scene(tiles(("meadow", (1, -1), (-1, 0), (0, -1), (-1, 1), (0, -2), (1, -2)), ("harbor", (1, 0)), ("lighthouse", (2, -1)), ("beach", (0, 1)),
                   ("ocean", (2, 0), (1, 1), (2, 1), (3, 0), (0, 2), (1, 2), (3, 1), (3, -1), (3, -2))),
             look("harbor-quay", at(1, 0, -7, 2), at(1, 0, 3, 3), up=0.8), look("harbor-house", at(1, 0, -4, -3), at(1, 0, 3, -7), up=1.6),
             look("lighthouse", at(2, -1, -8, -6), at(2, -1, 0, 0), up=3.0), look("beach-sand", at(0, 1, -4, -6), at(0, 1, 1, 2), up=-0.4),
             look("beach-wrack", at(0, 1, 3, -2), at(0, 1, 6, 5), up=-1.0))
# Forest, desert, tundra and swamp floors.
out += scene(tiles(("forest", (1, 0)), ("desert", (0, 1)), ("tundra", (-1, 0)), ("swamp_pool", (0, -1)), ("road_tunnel_portal", (-1, 1))),
             look("forest-floor", at(1, 0, -5, 5), at(1, 0, 0, 0), up=0.4), look("desert-floor", at(0, 1, -5, 4), at(0, 1, 1, 0), up=0.4),
             look("tundra-floor", at(-1, 0, 5, 5), at(-1, 0, 0, 0), up=0.3), look("swamp-pool", at(0, -1, 5, 6), at(0, -1, 0, 0), up=-0.2),
             look("tunnel-mouth", at(-1, 1, 7, 6), at(-1, 1, 0, 0), up=2.0))
# The ground's texture turns with the slope about the map's middle, so what counts is the distance ACROSS a river:
# the same bank 24 m and 144 m out.
for n, r in (("24m", 1), ("144m", 6)):
    x, z = at(0, r)
    out += scene([*tiles(("meadow", *[(0, k) for k in range(1, r)]), ("river_straight", (0, r), (1, r), (-1, r)), ("meadow", (0, r + 1))), {"cmd": "toggle", "what": "photo"}],
                 look(f"bank-{n}", (x + 3, z - 6.5), (x + 1, z + 4), up=-1.0), look(f"bank-down-{n}", (x, z - 5.6), (x + 0.6, z - 3.4), up=-1.3))
    out += [{"cmd": "toggle", "what": "photo"}, {"cmd": "wait", "frames": 5}]
# Views the first run had blocked or in shade.
PHOTO = {"cmd": "toggle", "what": "photo"}
out += scene([*tiles(("meadow", (1, -1), (-1, 0), (0, -1), (-1, 1), (0, -2), (1, -2)), ("harbor", (1, 0)), ("lighthouse", (2, -1)), ("beach", (0, 1)), ("ocean", (2, 0), (1, 1), (2, 1), (3, 0), (0, 2), (1, 2))), PHOTO],
             *[look(f"lighthouse-{k}", at(2, -1, *e), at(2, -1, -9.25, -1), up=2.6) for k, e in enumerate(((-3, 5), (-2, -2), (-12, 7), (-14, -6)))],
             *[look(f"beach-{k}", at(0, 1, *e), at(0, 1, *a), up=-0.3) for k, (e, a) in enumerate((((-8, -6), (-3, -3)), ((4, -8), (0, -4)), ((8, -4), (3, -3))))],
             look("quay-lit", at(1, 0, 3, -2), at(1, 0, -4, 4), up=0.6))
out += [PHOTO, {"cmd": "wait", "frames": 5}]
out += scene([*tiles(("forest", (1, 0)), ("meadow", (1, -1), (0, -1), (-1, 0))), PHOTO],
             *[look(f"forest-{k}", at(1, 0, *e), at(1, 0, *a), up=0.4) for k, (e, a) in enumerate((((-13, 0), (-6, 0)), ((0, 13), (0, 6)), ((9, 8), (4, 2)), ((0, 0), (6, 3))))])
out += [PHOTO, {"cmd": "wait", "frames": 5}]
out += scene([*tiles(("road_straight", (1, 0), (-1, 0)), ("house_cluster", (2, 0), (-2, 0)), ("meadow", (0, 1), (1, -1))), PHOTO],
             *[look(f"cars-{k}", at(2, 0, *e), at(2, 0, *a), up=0.9) for k, (e, a) in enumerate((((-2, 3), (3, -3)), ((-6, -1), (0, -5)), ((0, -1.5), (5, -5)), ((-7, 2.5), (-2, -4))))])
out += [{"cmd": "dump_state", "name": "cp-state"}, {"cmd": "exit"}]
(HERE / "closeup-play.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
print(sum(c["cmd"] == "screenshot" for c in out), "pictures")
