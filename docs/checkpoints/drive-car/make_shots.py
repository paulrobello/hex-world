#!/usr/bin/env python3
"""Writes the drive-a-car review scripts (P8, owner 2026-12-23), run by `make shots-drive-car` under
a booked load-sensitive window.

- `drive-village.json`: a dead-end road to a Y junction between two house clusters: taking a car, the
  road end, turning round, open road, the junction taken right, getting out.
- `drive-traffic.json`: the same village from the other arm, behind a car that lives there.
- `drive-crossing.json`: the crossing-queue world's level crossing, with its train.
- `drive-tunnel.json`: the elevation world's road tunnel, then its road at dusk and at night.
- `seats/seat.json`: the view from one seat; `seats/seats.sh` runs it once per spot tried.

The clock is fixed, so a script gives the same drive on every run; the waits were read off a scouting
run (`--scout`: the same scripts with a state dump every half second and no shots). `check.mjs` reads
every dump back and fails when a shot is not of what its name says.

Usage: python3 docs/checkpoints/drive-car/make_shots.py [--scout <dir>] (from the repo root).
"""

import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).parent
SPACING = 27.7128


def world(q, r):
    """A cell's centre in world metres (x, z)."""
    return SPACING * (q + r / 2), 24.0 * r


def place(tile, *cells):
    return [{"cmd": "select_tile", "id": tile}] + [{"cmd": "place", "q": q, "r": r} for q, r in cells]


# A tile rises once its pack is in, which takes wall time: every pack loads before the first tile is
# placed, so the same script gives the same traffic.
PACKS = [{"cmd": "select_tile", "id": t} for t in ("house_cluster", "forest", "oak", "windmill", "farm", "wheat_field")]
PACKS += [{"cmd": "wait", "frames": 900}]
HOLD = [{"cmd": "hover", "q": 12, "r": -12}, {"cmd": "wait", "frames": 240}]


# Frames of one scouting step: the dump and its `wait 29`.
STEP = 31


class Script:
    """A world, then commands. Scouting, the waits dump the state every STEP frames and nothing is
    shot, frame for frame with the script it scouts for."""

    def __init__(self, world, scout=False):
        self.s = PACKS + world + HOLD + [{"cmd": "walk", "on": True, "pointer_lock": None}]
        self.scout = scout
        self.n = 0

    def do(self, *cmds):
        self.s += cmds
        return self

    def dump(self):
        self.n += 1
        return self.do({"cmd": "dump_state", "name": f"scout-{self.n:03d}"})

    def wait(self, n):
        if not self.scout:
            return self.do({"cmd": "wait", "frames": n})
        left = n + 1
        while left >= STEP:
            self.dump().do({"cmd": "wait", "frames": STEP - 2})
            left -= STEP
        return self.do({"cmd": "wait", "frames": left - 1}) if left else self

    def shot(self, name):
        if self.scout:
            print(f"  {name}: after scout-{self.n:03d}")
            return self.dump().dump()
        return self.do({"cmd": "screenshot", "name": name}, {"cmd": "dump_state", "name": name})

    def verge(self, a, b, t=0.0, side=4.2):
        """Stands on the right-hand verge of the road from cell `a` to `b`, facing along it."""
        (ax, az), (bx, bz) = world(*a), world(*b)
        n = math.hypot(bx - ax, bz - az)
        dx, dz = (bx - ax) / n, (bz - az) / n
        x, z = ax + (bx - ax) * t - dz * side, az + (bz - az) * t + dx * side
        heading = math.degrees(math.atan2(dx, -dz)) % 360
        to = {"cmd": "walk_to", "x": round(x, 2), "z": round(z, 2), "heading": round(heading, 1), "pitch": -4}
        return self.do(to).wait(20)

    def ride(self, on):
        return self.do({"cmd": "ride", "on": on}).wait(6)

    def drive(self, throttle, brake=0, way=None):
        return self.do({"cmd": "drive", "throttle": throttle, "brake": brake, "exit": way})

    def turn(self):
        return self.do({"cmd": "turn_round"})

    def paint(self, name):
        return self.do({"cmd": "set_car_paint", "paint": name}).wait(10)

    def look(self, yaw, pitch=-3):
        return self.do({"cmd": "ride_look", "yaw": yaw, "pitch": pitch}).wait(4)

    def hour(self, h):
        return self.do({"cmd": "set_time_of_day", "hour": h, "auto": False, "speed": None}).wait(30)


def village_world():
    w = place("road_straight", (1, 0), (1, 1), (1, 2)) + place("road_junction", (1, 3))
    w += place("road_straight", (0, 4), (2, 3), (-1, 5), (3, 3)) + place("house_cluster", (-2, 6), (4, 3))
    w += place("forest", (0, 2), (2, 1)) + place("oak", (0, 1), (0, 3), (3, 2)) + place("wheat_field", (2, 2))
    w += place("farm", (1, 4)) + place("windmill", (0, 5)) + place("meadow", (2, 0), (2, 4), (-1, 4), (-1, 6), (3, 4))
    return w


def village(scout=False):
    s = Script(village_world(), scout)
    # Up to the dead end and round.
    s.verge((1, 1), (1, 0)).shot("drive-offer").ride(True).shot("drive-in-car")
    for paint in ("red", "white", "yellow"):
        s.paint(paint).shot(f"drive-paint-{paint}")
    s.paint("blue")
    s.drive(1).wait(400).shot("drive-road-end")
    s.hour(22.0).shot("drive-road-end-night").hour(12.0)
    s.turn().wait(100)
    for i in range(6):
        s.shot(f"drive-turn-{i}").wait(56)
    # Down the road and right at the junction.
    s.wait(60).drive(1, 0, "right").wait(230).shot("drive-open")
    s.look(-70).shot("drive-open-left").look(70).shot("drive-open-right").look(180).shot("drive-open-back").look(0)
    s.wait(130).shot("drive-junction").wait(180).shot("drive-junction-turn")
    # Asked to get out at speed on the straight beyond: the car brakes, then lets the driver out.
    s.wait(180).ride(False).shot("drive-stopping").wait(80).shot("drive-got-out").wait(60).shot("drive-walked-away")
    return s.s


def traffic(scout=False):
    """The village from the other arm: a car that lives there passes, and the drive follows it."""
    s = Script(village_world(), scout)
    s.verge((3, 3), (2, 3)).wait(645).ride(True).drive(1, 0, "left")
    s.wait(249).shot("drive-following").wait(564).shot("drive-following-close")
    return s.s


def crossing(scout=False):
    s = Script([{"cmd": "load", "path": "docs/checkpoints/crossing-queue/crossing-queue.hexworld"}], scout)
    s.verge((0, -3), (0, -4)).wait(900).ride(True).drive(1).wait(430).shot("drive-crossing-closed")
    s.wait(215).shot("drive-crossing-train").wait(40).shot("drive-crossing-train-side")
    s.wait(200).shot("drive-crossing-over").ride(False).shot("drive-crossing-refused")
    return s.s


def tunnel(scout=False):
    src = json.loads((HERE.parent / "elevation" / "smoke.json").read_text())
    s = Script([c for c in src if c["cmd"] not in ("exit", "wait")], scout)
    s.verge((1, 2), (2, 2)).ride(True).drive(1).wait(335).shot("drive-tunnel-mouth")
    s.wait(170).shot("drive-tunnel-inside").ride(False).shot("drive-tunnel-refused")
    s.wait(110).shot("drive-tunnel-end").wait(460)
    # Back the other way from the far end of the road, at dusk and at night.
    s.turn().wait(480).hour(18.4).drive(1).wait(120).shot("drive-dusk")
    s.hour(22.0).wait(20).shot("drive-night")
    return s.s


def seat(scout=False):
    """What `seats.sh` runs once per spot: in the car, from it at rest, looking ahead, left, right, back."""
    s = Script(village_world(), scout)
    s.verge((1, 1), (1, 2)).ride(True)
    for yaw in (0, -90, 90, 180):
        s.look(yaw).shot(f"seat-{yaw % 360:03d}")
    return s.s


SCRIPTS = {"village": village, "traffic": traffic, "crossing": crossing, "tunnel": tunnel}


def write(p, s):
    p.write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in s + [{"cmd": "exit"}]) + "\n]\n")
    print(f"wrote {p} ({len(s) + 1} commands)")


def main():
    if "--scout" in sys.argv:
        out = Path(sys.argv[sys.argv.index("--scout") + 1])
        for name, build in SCRIPTS.items():
            write(out / f"scout-{name}.json", build(True))
        return
    for name, build in SCRIPTS.items():
        write(HERE / f"drive-{name}.json", build())
    write(HERE / "seats" / "seat.json", seat())


if __name__ == "__main__":
    main()
