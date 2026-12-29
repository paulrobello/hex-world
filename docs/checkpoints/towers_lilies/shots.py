"""Writes kit.json (the kit scenario: the towers and lily pads from a walker's eye and the play camera, the sun ahead,
behind and to the side), play.json (a windmill in play worlds near and far from the map's middle) and water.json (the
pads on water, in every season). The before and after pictures of the review sheets come from kit.json. Run from the
repo root:

    python3 scripts/shots/piece.py --script docs/checkpoints/towers_lilies/kit.json --out <dir> --size 1280x800 -- \
        --scenario kit --tod 13 --clock fixed --offscreen on
"""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent

SUN = 35.0  # degrees from +x: the side the kit scenario's light falls on
# piece: (x, z, ground, wall radius)
TOWERS = {"windmill": (69.282, -24.0, -0.185, 2.7), "windmill_b": (96.995, -24.0, -0.185, 2.75), "lighthouse": (143.17, -25.0, 0.0, 2.2)}
PADS = {"lily_cluster": (-0.864, 91.303), "lily_cluster_b": (-1.145, 97.816), "lily_cluster_c": (4.299, 100.446)}


def shot(name, eye, aim, frames=30):
    return [{"cmd": "camera", "pos": [round(c, 3) for c in eye], "look_at": [round(c, 3) for c in aim]}, {"cmd": "wait", "frames": frames},
            {"cmd": "screenshot", "name": name}, {"cmd": "wait", "frames": 2}]


def at(q, r):
    return 16 * math.sqrt(3) * (q + r / 2), 24.0 * r


def world(*rows):
    out = [{"cmd": "new_world"}, {"cmd": "wait", "frames": 20}]
    for tile, *cells in rows:
        out.append({"cmd": "select_tile", "id": tile})
        out += [{"cmd": "place", "q": q, "r": r} for q, r in cells]
    return [*out, {"cmd": "hover", "q": 16, "r": -14}, {"cmd": "set_time_of_day", "hour": 13.0, "auto": False}, {"cmd": "wait", "frames": 420}]


def polar(x, z, deg, d):
    a = math.radians(deg)
    return x + d * math.cos(a), z + d * math.sin(a)


def write(name, out):
    (HERE / name).write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")


kit = [{"cmd": "wait", "frames": 300}]
for p, (x, z, y, r) in TOWERS.items():
    for side, deg in (("sun", SUN), ("side", SUN + 80), ("shade", SUN + 180)):
        ex, ez = polar(x, z, deg, r + 4.2)
        kit += shot(f"{p}-{side}", (ex, y + 1.7, ez), (x, y + 2.6, z))
    ex, ez = polar(x, z, SUN + 25, r + 1.4)
    kit += shot(f"{p}-near", (ex, y + 1.7, ez), (x, y + 1.6, z))
    ex, ez = polar(x, z, SUN + 25, r + 13)
    kit += shot(f"{p}-tall", (ex, y + 1.7, ez), (x, y + 7.5, z))
    for side, deg in (("play", SUN + 25), ("play-back", SUN + 205)):
        ex, ez = polar(x, z, deg, 55)
        kit += shot(f"{p}-{side}", (ex, 50, ez), (x, 5, z))
for p, (x, z) in PADS.items():
    ex, ez = polar(x, z, 40, 1.9)
    kit += shot(f"{p}-walk", (ex, 0.31, ez), (x, -1.39, z))
    ex, ez = polar(x, z, 220, 1.5)
    kit += shot(f"{p}-low", (ex, -0.75, ez), (x, -1.39, z))
kit += shot("lilies-play", (30, 32, 128), (0, -1.4, 96)) + [{"cmd": "exit"}]
write("kit.json", kit)

SHARP = [{"cmd": "toggle", "what": "photo"}, {"cmd": "photo", "dof": "off", "fov": 60, "pause_agents": False}]
play = []
for tag, q in (("near", 1), ("far", 9)):
    x, z = at(q, 0)
    row = [(k, 0) for k in range(1, q)]
    play += world(("meadow", *row), ("windmill", (q, 0)), ("meadow", (q, 1), (q, -1))) + SHARP
    play += shot(f"mill-{tag}", (x + 5.5, 1.7, z + 5.5), (x, 3.0, z), 45) + shot(f"mill-{tag}-play", (x + 45, 48, z + 45), (x, 4, z), 45)
    play += [{"cmd": "toggle", "what": "photo"}, {"cmd": "wait", "frames": 5}]
write("play.json", [*play, {"cmd": "exit"}])
# The scattered pads on real water in the water props' review world, in every season.
old = json.loads((HERE.parent / "water-props" / "review.json").read_text())
grown = next(i for i, c in enumerate(old) if c == {"cmd": "wait", "frames": 700})
water = [*old[: grown + 1], {"cmd": "set_time_of_day", "hour": 13.0, "auto": False}, *SHARP]
for season in ("summer", "spring", "autumn", "winter"):
    water += [{"cmd": "set_season", "season": season}, {"cmd": "wait", "frames": 240}]
    water += shot(f"pads-{season}", (-66.0, 0.6, 73.4), (-68.4, -1.39, 70.7), 60)
water += [{"cmd": "set_season", "season": "summer"}, {"cmd": "wait", "frames": 120}]
water += shot("pads-bend", (43.0, 0.5, 78.0), (40.4, -1.3, 75.3), 60) + shot("pads-play", (-31.3, 52, 110), (-69.3, -1, 72), 60)
write("water.json", [*water, {"cmd": "exit"}])
print(sum(c["cmd"] == "screenshot" for c in kit), sum(c["cmd"] == "screenshot" for c in play), "pictures")
