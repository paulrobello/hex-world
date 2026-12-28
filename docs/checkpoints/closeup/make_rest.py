"""Writes closeup-rest.json: trains, hedges, pebbles, river stones, lily pads, the forest floor and parked cars in real
play worlds from a standing person's eye, everything in focus. Run from the repo root."""
import json
import pathlib

from make_play import at, look, scene, tiles

SHARP = [{"cmd": "toggle", "what": "photo"}, {"cmd": "photo", "dof": "off", "fov": 60, "pause_agents": False}]
CLOSE = [{"cmd": "toggle", "what": "photo"}, {"cmd": "wait", "frames": 5}]
out = []


def world(setup, *views):
    global out
    out += scene([*setup, *SHARP], *views) + CLOSE


def later(frames, *views):
    return [{"cmd": "wait", "frames": frames}, *[c for v in views for c in v]]


# The line runs on its own row, clear of the start meadow, so the two stations connect and get a train.
rail = tiles(("rail_station", (0, 1)), ("rail_straight", (1, 1), (2, 1)), ("rail_station", (3, 1)), ("meadow", (1, 0), (0, 2), (1, 2)))
world(rail, *[later(200, look(f"train-n-{k}", at(1, 1, -4, -5), at(1, 1, 1, 0), up=1.6), look(f"train-s-{k}", at(1, 1, 4, 5), at(1, 1, -1, 0), up=1.6),
                    look(f"train-stop-{k}", at(0, 1, -8, 6), at(0, 1, 0, 0), up=1.8)) for k in range(8)])
world(tiles(("river_spring", (1, 0)), ("river_straight", (0, 1)), ("meadow", (0, -1), (1, -1), (-1, 1))),
      *[look(f"spring-{k}", at(1, 0, *e), at(1, 0, *a), up=-1.2) for k, (e, a) in enumerate((((7, 6), (2, 1)), ((-6, 7), (-1, 1)), ((0, -7), (0, -1))))])
world(tiles(("wheat_field", (1, 0), (0, 1)), ("meadow", (1, 1), (-1, 0), (1, -1), (0, 2)), ("farm", (-1, 1))),
      look("hedge-edge", at(1, 0, 0, 0), at(1, 0, 11, 7), up=0.9), look("hedge-meadow", at(1, 1, -4, -2), at(1, 1, -8, -9), up=0.9),
      look("hedge-start", at(0, 0, 6, 4), at(0, 0, 12, 7), up=0.9), look("hedge-end", at(0, 0, 9, 2), at(0, 0, 13.8, 8), up=0.9))
world(tiles(("beach", (0, 1)), ("ocean", (0, 2), (-1, 2), (1, 1)), ("beach", (-1, 1))),
      *[look(f"pebbles-{k}", at(q, 1, *e), at(q, 1, *a), up=-0.4) for k, (q, e, a) in enumerate(((0, (-7, -4), (-4, -2)), (0, (0, -4), (3, -2)), (0, (6, -5), (4, -2)), (-1, (-5, -5), (-2, -2)), (-1, (3, -5), (6, -2))))])
world(tiles(("forest", (1, 0), (2, 0)), ("meadow", (1, 1), (0, 1))),
      *[look(f"forest-{k}", at(1, 0, *e), at(1, 0, *a), up=0.2) for k, (e, a) in enumerate((((3, 15), (1, 8)), ((-13, 4), (-7, 2)), ((-10, 10), (-5, 4)), ((9, 12), (5, 6))))])
world(tiles(("road_straight", (1, 0), (-1, 0)), ("house_cluster", (2, 0), (-2, 0)), ("meadow", (0, 1))),
      *[look(f"cars-{k}", at(q, 0, *e), at(q, 0, *a), up=0.9) for k, (q, e, a) in enumerate(((2, (-7, 6), (0, -3)), (2, (-3, 7), (1, -3)), (-2, (7, 6), (0, -3)), (-2, (3, 7), (-1, -3))))])
out += [{"cmd": "dump_state", "name": "cp-state"}, {"cmd": "exit"}]
pathlib.Path(__file__).with_name("closeup-rest.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
print(sum(c["cmd"] == "screenshot" for c in out))
