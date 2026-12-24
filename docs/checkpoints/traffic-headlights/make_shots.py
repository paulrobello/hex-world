#!/usr/bin/env python3
"""Night stills of where the headlight pools of traffic and the train start (owner DCQ7, 2026-12-23).

The crossing-queue world at 22:00 on the fixed clock, so one script gives the same traffic on every
build. `scout` writes a run that only dumps the state; `pick` reads its dumps, finds each car kind and
the train on a straight with nothing close by, and writes `headlights.json`, which looks at the front
of each from both sides, then at the level crossing. `check` compares two runs' dumps:
every vehicle must stand in the same place in both, or the pair does not compare like with like.

Usage (repo root):
  python3 docs/checkpoints/traffic-headlights/make_shots.py scout <script.json>
  python3 docs/checkpoints/traffic-headlights/make_shots.py pick <dumps dir> <script.json>
  python3 docs/checkpoints/traffic-headlights/make_shots.py check <before dir> <after dir>
"""

import json
import math
import sys
from pathlib import Path

WORLD = "docs/checkpoints/crossing-queue/crossing-queue.hexworld"
# Frames between scouting dumps, and how many dumps.
STEP = 12
DUMPS = 640
# The camera beside a front: metres to the side, up and ahead of it, and what it looks at ahead of it.
SIDE, UP, AHEAD, LOOK = 10.0, 5.5, 1.5, 1.0
# From the car's origin to its front (`headlights.rs`); a train's position is its front already.
FRONT = {"sedan": 2.14, "van": 2.49, "pickup": 2.40, "train": 0.0}
# The level crossing (dump, name, camera): the queue at the closed crossing from either side of the train
# (owner report, 2026-12-23), and a pickup driving up to the open deck.
CROSSING = [
    (281, "night-queue", [-28, 16, -66], [-50, 0.5, -90]),
    (284, "night-queue-far", [-73, 9, -110], [-58, 0.5, -98]),
    (331, "night-deck", [-49, 8, -109], [-57.5, 0.4, -97]),
]
MASK = (1 << 64) - 1


def kind(car):
    """`CarKind::from_seed` (crates/hex-play/src/cars.rs)."""
    z = ((car ^ 0x6B69_6E64) + 0x9E37_79B9_7F4A_7C15) & MASK
    z = ((z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB) & MASK
    return ("sedan", "sedan", "van", "pickup")[(z ^ (z >> 31)) % 4]


def start():
    s = [{"cmd": "select_tile", "id": t} for t in ("house_cluster", "forest", "oak", "windmill", "farm", "wheat_field")]
    s += [{"cmd": "wait", "frames": 900}, {"cmd": "load", "path": WORLD}, {"cmd": "wait", "frames": 30}]
    s += [{"cmd": "set_time_of_day", "hour": 22.0, "auto": False, "speed": None}]
    return s + [{"cmd": "camera", "pos": [-28, 16, -66], "look_at": [-50, 0.5, -90]}, {"cmd": "hover", "q": 8, "r": -8}]


def write(path, s):
    Path(path).write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in s + [{"cmd": "exit"}]) + "\n]\n")
    print(f"wrote {path} ({len(s) + 1} commands)")


def scout(path):
    s = start()
    for i in range(DUMPS):
        s += [{"cmd": "dump_state", "name": f"hl-{i:03d}"}, {"cmd": "wait", "frames": STEP - 2}]
    write(path, s)


def vehicles(play):
    """{(kind, id): (x, z, on the road)} of one dump."""
    out = {(kind(c["id"]), c["id"]): (c["x"], c["z"], c["phase"] == "road") for c in play["car_list"]}
    out.update({("train", t["id"]): (t["x"], t["z"], t["waiting"] == "none") for t in play["train_list"]})
    return out


def camera(front, way, side):
    (x, z), (dx, dz) = front, way
    pos = [x + dx * AHEAD - dz * SIDE * side, UP, z + dz * AHEAD + dx * SIDE * side]
    look = [x + dx * LOOK, 0.3, z + dz * LOOK]
    return {"cmd": "camera", "pos": [round(v, 2) for v in pos], "look_at": [round(v, 2) for v in look]}


def pick(dumps, path):
    seen = [vehicles(json.loads((Path(dumps) / f"hl-{i:03d}.json").read_text())["play"]) for i in range(DUMPS)]
    found, taken = [], set()
    # One train: on its way back along the line its engine runs at the rear.
    want = {k: 1 if k == "train" else 2 for k in FRONT}
    for i in range(1, DUMPS - 3):
        if any(abs(i - t) < 4 for t in taken):
            continue
        for key, (x, z, moving) in seen[i].items():
            if not want[key[0]] or not moving:
                continue
            path4 = [seen[j].get(key) for j in range(i - 1, i + 3)]
            if None in path4:
                continue
            legs = [(b[0] - a[0], b[1] - a[1]) for a, b in zip(path4, path4[1:])]
            size = [math.hypot(*v) for v in legs]
            if min(size) < 0.6:
                continue
            ways = [(v[0] / n, v[1] / n) for v, n in zip(legs, size)]
            if any(ways[0][0] * w[0] + ways[0][1] * w[1] < 0.9995 for w in ways):
                continue
            others = [v for k, v in seen[i].items() if k != key]
            if any(math.hypot(v[0] - x, v[1] - z) < 14 for v in others):
                continue
            # Two cars of a kind in different places.
            near = [f for f in found if f["kind"] == key[0]]
            way = ways[1]
            if any(math.hypot(f["at"][0] - x, f["at"][1] - z) < 20 for f in near):
                continue
            speed = size[1] / STEP
            found.append({"dump": i, "kind": key[0], "id": key[1], "at": (x, z), "way": way, "speed": speed})
            want[key[0]] -= 1
            taken.add(i)
            break
    if missing := [k for k in FRONT if all(f["kind"] != k for f in found)]:
        sys.exit(f"no clear view of: {missing}")
    s, dump, count = start(), 0, {}
    events = [(f["dump"], f) for f in found] + [(at, (name, pos, look)) for at, name, pos, look in CROSSING]
    for at, f in sorted(events, key=lambda e: e[0]):
        # Two frames for the camera to arrive; a dump and its wait are STEP frames.
        s.append({"cmd": "wait", "frames": (at - dump) * STEP - 1})
        dump = at + 1
        if isinstance(f, tuple):
            name, pos, look = f
            s += [{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": 2}]
            s += [{"cmd": "screenshot", "name": name}, {"cmd": "dump_state", "name": name}]
            s += [{"cmd": "wait", "frames": STEP - 7}]
            continue
        n = count[f["kind"]] = count.get(f["kind"], 0) + 1
        for j, side in enumerate((1, -1)):
            ahead = FRONT[f["kind"]] + f["speed"] * (4 + 5 * j)
            front = (f["at"][0] + f["way"][0] * ahead, f["at"][1] + f["way"][1] * ahead)
            name = f"night-{f['kind']}-{n}-{'right' if side > 0 else 'left'}"
            s += [camera(front, f["way"], side), {"cmd": "wait", "frames": 1}]
            s += [{"cmd": "screenshot", "name": name}, {"cmd": "dump_state", "name": name}]
        s += [{"cmd": "wait", "frames": 1}]
        print(f"  {f['kind']} {f['id']} at dump {f['dump']}, {f['at']}, heading {f['way'][0]:.2f} {f['way'][1]:.2f}")
    write(path, s)


def check(before, after):
    bad = 0
    for p in sorted(Path(before).glob("night-*.json")):
        if p.stem.endswith("-shots"):
            continue
        a, b = (vehicles(json.loads((Path(d) / p.name).read_text())["play"]) for d in (before, after))
        off = max((math.hypot(a[k][0] - b[k][0], a[k][1] - b[k][1]) for k in a if k in b), default=0.0)
        ok = a.keys() == b.keys() and off < 0.02
        bad += not ok
        print(f"{'ok  ' if ok else 'FAIL'} {p.stem}: {len(a)} vehicles, at most {off:.2f} m apart")
    sys.exit(bad > 0)


if __name__ == "__main__":
    {"scout": scout, "pick": pick, "check": check}[sys.argv[1]](*sys.argv[2:])
