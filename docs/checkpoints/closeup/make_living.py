"""Writes closeup-living.json: townspeople, birds, fish and tunnel mouths from a standing person's eye. The bird, fish
and tunnel worlds are the ones their own checkpoints build. Run from the repo root."""
import json
import pathlib

from make_play import scene, tiles

HERE = pathlib.Path(__file__).parent
CHECKS = HERE.parent
PHOTO = [{"cmd": "toggle", "what": "photo"}, {"cmd": "photo", "dof": "off", "fov": 60, "pause_agents": False}]


def wait(n):
    return {"cmd": "wait", "frames": n}


def shot(name):
    return [{"cmd": "screenshot", "name": f"cl-{name}"}, wait(2)]


def view(name, pos, aim, settle=30):
    return [{"cmd": "camera", "pos": pos, "look_at": aim}, wait(settle), *shot(name)]


def upto(path, stop):
    """The world a checkpoint script builds, up to its first `stop` command."""
    script = json.loads((CHECKS / path).read_text())
    n = next(i for i, c in enumerate(script) if c["cmd"] == stop)
    return [{"cmd": "new_world"}, wait(20), *script[:n]]


# People: the player bars the pavement until some queue up, then looks at them from the front and the side.
AP, Z = 13.856, 24.0
street = tiles(("town_street", (0, 1), (1, 1)), ("road_straight", (2, 1), (-1, 1)), ("meadow", (1, 0), (2, 0), (-1, 2), (0, 2), (1, 2)))
out = scene([*street], [{"cmd": "walk", "on": True}, wait(60)])


def stand(x, z, heading, pitch, settle):
    return [{"cmd": "walk_to", "x": x, "z": z, "heading": heading, "pitch": pitch}, wait(settle)]


for n, (gate, lane, heading, side) in enumerate(((AP + 4, Z - 4.2, 90, 1), (AP - 4, Z - 4.9, 270, -1), (AP - 4, Z + 4.2, 270, -1), (AP + 4, Z + 4.9, 90, 1))):
    out += stand(gate, lane, heading, -6, 2400) + shot(f"people-{n}-meet")
    kerb = Z + (3.2 if lane > Z else -3.2)
    for k in range(5):
        out += stand(gate + side * (0.8 + 1.3 * k), kerb, 180 if lane > Z else 0, -10, 3) + shot(f"people-{n}-side-{k}")
out += [{"cmd": "walk", "on": False}, wait(10)]

# Birds on a roost and overhead, fish off the beach and in the river.
script = json.loads((CHECKS / "boids/boids.json").read_text())
n = next(i for i, c in enumerate(script) if c.get("name") == "boids-02-roost-close")
out += [{"cmd": "new_world"}, wait(20), *[c for c in script[1:n] if c["cmd"] not in ("screenshot", "dump_state")]]
out += view("birds-roost", [-5.6, 8.3, -23.7], [-8.9, 7.45, -25.1]) + view("birds-roost-near", [-7.4, 7.9, -24.4], [-8.9, 7.45, -25.1])
out += view("birds-from-ground", [-4, 1.7, -14], [-12, 7.5, -25])
for k in range(4):
    out += view(f"fish-sea-{k}", [82, 0.4, 4], [84.5, -2.8, 0], 90)
for k in range(4):
    out += view(f"fish-river-{k}", [-22, 0.6, 33], [-25.5, -1.8, 29.5], 90)
out += [{"cmd": "toggle", "what": "photo"}, wait(5)]

# Tunnel mouths: from the approach, beside the arch, and just inside looking out.
rail = upto("rail-lod-and-tunnel-ring/rail-tunnel.json", "camera")
out += [*rail, *view("rail-mouth", [97.586, 1.7, 119.825], [93.067, 2.6, 113.197]), *view("rail-arch", [92.79, 1.7, 112.317], [94.218, 4.65, 112.59]),
        *view("rail-foot", [95.6, 1.7, 115.2], [92.2, 0.8, 113.6])]
out += [{"cmd": "toggle", "what": "photo"}, wait(5), {"cmd": "walk", "on": False}, wait(5)]
road = upto("rail-lod-and-tunnel-ring/road-long.json", "camera")
out += [*road, *view("road-mouth", [61.082, 1.8, 52.997], [58.72, 2.52, 59.557]), *view("road-arch", [60.144, 1.7, 56.772], [59.396, 2.99, 59.167]),
        *view("road-inside", [63.455, 1.7, 64.907], [64.352, 1.7, 57.46])]
out += [{"cmd": "exit"}]
(HERE / "closeup-living.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
