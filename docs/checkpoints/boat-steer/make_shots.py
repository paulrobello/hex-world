#!/usr/bin/env python3
"""Writes the steer-a-boat review scripts (P8, owner 2026-12-28), run by `make shots-boat-steer` under
a booked load-sensitive window, on `docs/checkpoints/boats-play/boats.hexworld`:

- `steer-river.json`: the moored rowing boat taken from its landing stage, rowed to the road bridge,
  turned round, left at the bank and taken again.
- `steer-mouth.json`: a rowing boat brought to the bank below the bridge, rowed out of the mouth to sea.
- `steer-sail.json`: a sailing boat taken off the beach, sailed out on both tacks, at dusk and night.
- `steer-photo.json`: photo mode opened and closed aboard, then a world loaded aboard.
- `steer-winter.json`: the rowing boat on the frozen river.

The clock is fixed, so a script gives the same trip on every run. `check.mjs` reads every dump back.
"""

import json
from pathlib import Path

HERE = Path(__file__).parent
STAGE = (41.569, 28.2)


class Script:
    def __init__(self):
        self.s = [
            {"cmd": "load", "path": "docs/checkpoints/boats-play/boats.hexworld"},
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


s = Script().go(*STAGE, 0, -25).shot("boat-offer").ride().shot("boat-aboard")
s.look(0, -35).shot("boat-aboard-down").look(0, -3)
s.helm(1, 0, 160).shot("boat-row")
s.look(100, -20).shot("boat-row-side").look(0, -3)
s.helm(0, 1, 210).helm(0, 0, 60).shot("boat-turned")
s.helm(1, 0, 1000).shot("boat-bridge")
s.helm(-1, 0, 90).helm(0, 0, 120).ride().shot("boat-ashore")
s.ride().shot("boat-again")
s.write("steer-river.json")

s = Script().go(124.7, 18.0, 90, -15).shot("boat-bank").ride().shot("boat-bank-aboard").look(0, -3)
s.helm(1, 0, 500).shot("boat-mouth").helm(1, 0, 500).shot("boat-sea")
s.write("steer-mouth.json")

s = Script().go(157.0, 21.0, 180, -10).shot("boat-beach").ride().shot("boat-sail-aboard").look(0, -3)
s.helm(1, 1, 150).helm(1, 0, 200).shot("boat-sail")
s.look(-60, -15).shot("boat-sail-side").look(25, -50).shot("boat-sail-down").look(150, -45).shot("boat-sail-aft").look(0, -3)
s.ride().shot("boat-no-shore")
s.helm(1, 1, 300).helm(1, 0, 100).shot("boat-tack")
s.do({"cmd": "set_time_of_day", "hour": 18.3, "auto": False}).wait(60).shot("boat-sail-dusk")
s.do({"cmd": "set_time_of_day", "hour": 22.0, "auto": False}).wait(60).shot("boat-sail-night")
s.write("steer-sail.json")

s = Script().go(*STAGE, 0, -25).ride().helm(1, 0, 100)
s.do({"cmd": "toggle", "what": "photo"}).wait(60).shot("boat-photo")
s.do({"cmd": "toggle", "what": "photo"}).wait(60).shot("boat-photo-back").helm(1, 0, 60).shot("boat-photo-on")
s.do({"cmd": "load", "path": "docs/checkpoints/boats-play/boats.hexworld"}).wait(300).shot("boat-loaded")
s.write("steer-photo.json")

s = Script().do({"cmd": "set_season", "season": "winter", "turn": False, "auto": False, "length": None}).wait(900)
s.go(*STAGE, 0, -25).ride().helm(1, 0, 160).shot("boat-winter").look(180, -10).shot("boat-winter-wake")
s.write("steer-winter.json")
