"""Writes oak.json and harbour.json: the three birds at arm's length, in flight from below and at play distance.
The worlds are the boid and gull checkpoints' own; the cameras are worked out from the perch points. Run from the repo
root, then run each script twice, on the build before and the build after (perched birds pose the same in both; birds in the air do not):

    target/release/hex-world --scenario play --seed <1 goldfinches, 4 starlings on the oak> --tier high --tilt off
      --clock fixed --water_clock fixed --fps off --size 1440x1080 --script docs/checkpoints/birds-close/oak.json
"""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
CHECKS = HERE.parent
PHOTO = {"cmd": "toggle", "what": "photo"}


def lens(fov):
    return {"cmd": "photo", "dof": "off", "fov": fov, "pause_agents": False}


def wait(n):
    return {"cmd": "wait", "frames": n}


def upto(path, name):
    script = json.loads((CHECKS / path).read_text())
    return script[:next(i for i, c in enumerate(script) if c.get("name") == name)]


def view(name, pos, aim, settle=2):
    return [{"cmd": "camera", "pos": [round(v, 3) for v in pos], "look_at": [round(v, 3) for v in aim]}, wait(settle),
            {"cmd": "screenshot", "name": name}, wait(2)]


def around(name, perch, face, lift, views):
    """Views (label, angle from the bill in degrees, distance, height over the bird's middle) of a perched bird."""
    x, y, z = perch
    yaw = math.atan2(face[1], face[0])
    out = []
    for label, deg, dist, up in views:
        a = yaw + math.radians(deg)
        out += view(f"{name}-{label}", (x + math.cos(a) * dist, y + lift + up, z + math.sin(a) * dist), (x, y + lift, z))
    return out


# The oak's perches 8 (low, by the owner's path) and 0 (the crown), world space (`boids::plan::roosts`).
CLOSE = [("side", 80, 1.15, 0.12), ("other", -75, 1.15, 0.25), ("rear", 160, 1.2, 0.45), ("front", 35, 1.2, 0.2)]
oak = [*upto("boids/boids.json", "boids-02-roost"), *view("oak-play", (-1, 17, -8), (-14.5, 7, -25)), lens(40)]
oak += around("oak-low", (-7.710, 8.863, -25.056), (0.986, -0.169), 0.09, CLOSE)
oak += around("oak-top", (-12.925, 13.310, -22.964), (0.669, 0.744), 0.09, CLOSE)
oak += [{"cmd": "exit"}]

# The harbour stands at (27.713, 0); its gulls face the sea.
SEA = (0.866, 0.5)
CLOSE = [("side", 85, 1.6, 0.15), ("other", -80, 1.6, 0.3), ("rear", 155, 1.6, 0.6), ("behind", 180, 1.6, 0.5), ("front", 40, 1.5, 0.2)]
gull = upto("bird_gull/gull.json", "gl-perch-state")
gull += [*view("gull-play", (23.08, 5.0, 10.03), (31.07, 0.6, 3.09), 4), PHOTO, lens(40)]
gull += around("gull-bollard", (30.767, 0.85, 3.611), SEA, 0.12, CLOSE)
gull += around("gull-feet", (30.767, 0.85, 3.611), SEA, 0.04, [("side", 70, 0.8, 0.22), ("front", 20, 0.8, 0.24)])
gull += around("gull-ridge", (31.767, 4.58, -7.821), SEA, 0.12, [("front", 35, 1.7, 0.25), ("rear", 150, 1.7, 0.5)])
gull += around("gull-ridge-feet", (31.767, 4.58, -7.821), SEA, 0.04, [("front", 30, 0.8, 0.26)])
# The launch at 22 s, over the head of someone on the quay under the store's ridge.
gull += [lens(50), wait(660)]
for k in range(24):
    gull += view(f"gull-launch-{k:02}", (35.0, 1.7, -4.2), (33.2, 6.6, -6.6), 2)
gull += [lens(45)]
for k in range(4):
    gull += view(f"gull-sky-{k}", (36, 30, 14), (40, 8, -2), 40)
gull += [{"cmd": "exit"}]

for name, script in (("oak", oak), ("harbour", gull)):
    (HERE / f"{name}.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in script) + "\n]\n")
