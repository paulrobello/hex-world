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

# Songbirds on an oak (the boid checkpoint's own moment, then nearer), gulls on the harbour's bollards, fish in a spring.
script = json.loads((CHECKS / "boids/boids.json").read_text())
n = next(i for i, c in enumerate(script) if c.get("name") == "boids-02-roost-close")
out += [{"cmd": "new_world"}, wait(20), *script[1:n], *shot("birds-oak")]
# The finch sits up and right of that aim: over the leaves toward it.
for k, (up, side) in enumerate(((0.9, 0.0), (1.3, 0.0), (0.9, -1.2))):
    out += view(f"birds-oak-near-{k}", [-6.4 + side, 8.6 + up, -24.3], [-9.6 + side, 8.5, -26.2], 2)
out += [{"cmd": "toggle", "what": "photo"}, wait(5)]
script = json.loads((CHECKS / "bird_gull/gull.json").read_text())
n = next(i for i, c in enumerate(script) if c.get("name") == "gl-perch-bollard-close")
out += [{"cmd": "new_world"}, wait(20), *script[:n], *shot("gulls-bollard")]
for k, (dx, dz) in enumerate(((-1.5, 1.2), (-1.8, -0.4), (1.2, 1.5), (-0.7, 0.8))):
    out += view(f"gulls-bollard-near-{k}", [31.07 + dx, 1.7, 3.09 + dz], [31.07, 1.0, 3.09], 2)
if any(c == {"cmd": "toggle", "what": "photo"} for c in script[:n]):
    out += [{"cmd": "toggle", "what": "photo"}, wait(5)]
out += scene([*tiles(("meadow", (0, 1)), ("river_straight", (0, 2), (-1, 2)), ("river_spring", (1, 1)), ("meadow", (0, 3), (-1, 3))), *PHOTO])
for k in range(8):
    out += view(f"fish-spring-{k}", [40.6, -0.5, 25.6], [39.4, -1.9, 24.0], 60)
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
