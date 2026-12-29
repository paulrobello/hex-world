#!/usr/bin/env python3
"""Writes the steer-the-ship review scripts (P8 phase 2, owner 2026-12-28), run by `make shots-ship-steer`
under a booked load-sensitive window, on `docs/checkpoints/ship-steer/bay.hexworld`, where she lies at
(27.7, 16.1) off the start meadow's beach:

- `steer-trip.json`: seen from the sand, boarded, under way, looking round and down at the deck, turning,
  refused going ashore at sea, astern, then ashore again at the beach she left.
- `steer-light.json`: dusk and night in the wheelhouse and from the beach.
- `steer-anchor.json`: at anchor from outside, near and far.
- `steer-back.json`: ashore at once and aboard again.
- `steer-beach.json`: from the beach at night.
- `steer-outside.json`: photo mode opened and closed aboard, then a load aboard.
- `steer-winter.json`: the same sea in winter.

The clock is fixed, so a script gives the same trip on every run. `check.mjs` reads every dump back.
"""

import json
import math
from pathlib import Path

HERE = Path(__file__).parent
SAND = (18.2, 10.6)
FACING = 120


class Script:
    def __init__(self):
        self.s = [
            {"cmd": "load", "path": "docs/checkpoints/ship-steer/bay.hexworld"},
            {"cmd": "wait", "frames": 900},
            {"cmd": "walk", "on": True, "pointer_lock": None},
            {"cmd": "wait", "frames": 5},
        ]

    def do(self, *cmds):
        self.s += cmds
        return self

    def wait(self, n):
        return self.do({"cmd": "wait", "frames": n})

    def go(self, x, z, heading, pitch=-8):
        return self.do({"cmd": "walk_to", "x": x, "z": z, "heading": heading, "pitch": pitch}).wait(40)

    def ride(self, on=None):
        return self.do({"cmd": "ride", "on": on}).wait(20)

    def helm(self, ahead, turn, frames):
        return self.do({"cmd": "helm", "ahead": ahead, "turn": turn}).wait(frames)

    def look(self, yaw, pitch):
        return self.do({"cmd": "ride_look", "yaw": yaw, "pitch": pitch}).wait(3)

    def shot(self, name):
        return self.do({"cmd": "dump_state", "name": name}, {"cmd": "screenshot", "name": name}).wait(3)

    def write(self, name):
        self.do({"cmd": "exit"})
        # A shot's state dump lands beside the scripts under the shot's name.
        assert not any(c.get("name") == Path(name).stem for c in self.s), name
        rows = ",\n".join("  " + json.dumps(c) for c in self.s)
        (HERE / name).write_text(f"[\n{rows}\n]\n")


# Where she is when photo mode opens, and her heading: read from `ship-photo.json`.
UNDER_WAY = (34.93, 48.83)
HEADING = 155.3


def photo(s, fore, y, starboard):
    """The photo camera, `fore` m ahead of her middle and `starboard` m off."""
    a = math.radians(HEADING)
    (x, z), (dx, dz) = UNDER_WAY, (math.sin(a), -math.cos(a))
    at = [x + dx * fore - dz * starboard, y, z + dz * fore + dx * starboard]
    look = [x + dx * (fore * 0.3), -0.5, z + dz * (fore * 0.3)]
    return s.do({"cmd": "camera", "pos": [round(v, 2) for v in at], "look_at": [round(v, 2) for v in look]}).wait(5)


HOUR = lambda h: {"cmd": "set_time_of_day", "hour": h, "auto": False}


s = Script().go(*SAND, FACING, -2).shot("ship-offer").go(*SAND, FACING + 180, -8).shot("ship-turned-away")
s.go(*SAND, FACING, -4).ride().shot("ship-aboard").look(0, -40).shot("ship-wheel").look(0, -3)
s.helm(1, -0.4, 500).helm(1, 0, 200).shot("ship-ahead")
s.look(0, -28).shot("ship-deck-down").look(-70, -30).shot("ship-deck-port").look(70, -30).shot("ship-deck-starboard")
s.look(180, -8).shot("ship-aft").look(0, -3)
s.ride().shot("ship-no-shore")
s.helm(0.7, -1, 700).shot("ship-turning").look(0, -40).shot("ship-wheel-over").look(0, -3)
s.helm(-1, 0, 900).shot("ship-astern")
s.write("steer-trip.json")

s = Script().go(*SAND, FACING, -4).ride().helm(0, 0, 60).ride().shot("ship-ashore")
s.ride().shot("ship-again")
s.write("steer-back.json")

s = Script().do(HOUR(18.3)).go(*SAND, FACING, -2).shot("ship-beach-dusk").ride().helm(1, -0.4, 500).helm(1, 0, 200)
s.shot("ship-dusk").do(HOUR(22.0)).wait(60).shot("ship-night").look(0, -40).shot("ship-night-wheel")
s.look(0, -20).shot("ship-night-deck")
s.write("steer-light.json")

s = Script().do(HOUR(22.0)).go(*SAND, FACING, -2).shot("ship-beach-night")
s.write("steer-beach.json")

SHIP = (27.68, 16.05)


def cam(s, dx, y, dz):
    """The orbit camera on the ship at anchor."""
    x, z = SHIP
    return s.do({"cmd": "camera", "pos": [x + dx, y, z + dz], "look_at": [x, 0.5, z]}).wait(20)


s = Script()
s.s = s.s[:2]
cam(s, 6, 6, 21).shot("ship-anchor-bow")
cam(s, -20, 7, -14).shot("ship-anchor-shore")
cam(s, 40, 45, 50).shot("ship-anchor-far")
s.write("steer-anchor.json")

s = Script().go(*SAND, FACING, -4).ride().helm(1, -0.4, 500).helm(1, 0, 200)
s.do({"cmd": "toggle", "what": "photo"}).wait(30).shot("ship-photo")
s.do({"cmd": "photo", "dof": "off"})
photo(s, 9, 6, 13).shot("ship-wash-bow")
photo(s, -16, 7, -11).shot("ship-wash-stern")
photo(s, -14, 26, 0.5).shot("ship-wash-above")
photo(s, -11, 1.6, 6).shot("ship-screw")
s.do({"cmd": "toggle", "what": "photo"}).wait(30).helm(1, 0, 300).shot("ship-photo-on")
s.do({"cmd": "load", "path": "docs/checkpoints/ship-steer/bay.hexworld"}).wait(300).shot("ship-loaded")
s.write("steer-outside.json")

s = Script().do({"cmd": "set_season", "season": "winter", "turn": False, "auto": False, "length": None}).wait(900)
s.go(*SAND, FACING, -2).shot("ship-winter-beach").ride().helm(1, -0.4, 500).helm(1, 0, 200).shot("ship-winter")
s.look(0, -28).shot("ship-winter-deck")
s.write("steer-winter.json")
