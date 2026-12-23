#!/usr/bin/env python3
"""Writes the ride-the-train review scripts (P8, owner 2026-12-23), run by `make shots-ride-train`
under a booked load-sensitive window.

Three worlds, since a station stands on the ground, a viaduct joins raised rail and a tunnel runs
under a hill:

- `ride-loop.json`: the triangle loop round the start meadow with a station on its north side.
- `ride-viaduct.json`: the loop on level 2 with a viaduct on its west side.
- `ride-tunnel.json`: a line down q = 1 through a rail tunnel, as `open_tunnels` lays it.

The clock is fixed, so the trains are in the same place at the same frame on every run; the waits
below were read off a scouting run (`--scout`: the same worlds, a state dump every half second and no
shots). `check.mjs` reads every dump back and fails when a shot is not of what its name says.

Usage: python3 docs/checkpoints/ride-train/make_shots.py [--scout <dir>] (from the repo root).
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).parent


def place(tile, cells, level=None):
    out = [{"cmd": "select_tile", "id": tile}]
    for q, r in cells:
        c = {"cmd": "place", "q": q, "r": r}
        if level is not None:
            c["level"] = level
        out.append(c)
    return out


STRAIGHTS = [(1, -1), (1, 0), (0, 1), (-1, 1)]
BENDS = [(2, -1), (-1, 2), (-1, -1)]


def loop_world():
    s = place("rail_station", [(0, -1)]) + place("rail_straight", STRAIGHTS + [(-1, 0)])
    s += place("rail_bend_60", BENDS)
    s += place("forest", [(3, -2), (-2, 0), (-1, 3), (-2, 3)]) + place("oak", [(2, -2), (1, 1), (-2, 2)])
    s += place("windmill", [(2, 0)]) + place("farm", [(0, 2)]) + place("wheat_field", [(0, -2)])
    s += place("meadow", [(3, -1), (1, -2), (-1, -2), (-2, 1), (-2, -1)])
    return s


def viaduct_world():
    s = place("rail_straight", [(0, -1)] + STRAIGHTS, 2) + place("rail_viaduct_l2", [(-1, 0)], 0)
    s += place("rail_bend_60", BENDS, 2)
    s += place("forest", [(-2, 0), (-2, 1)], 0) + place("forest", [(-1, 3), (3, -2)], 2)
    s += place("oak", [(0, 2), (-1, -2)], 2) + place("windmill", [(2, 0)], 2)
    s += place("meadow", [(-2, 3), (1, 1), (3, -1), (2, -2), (1, -2), (0, -2)], 2)
    return s


def tunnel_world():
    s = place("rail_straight", [(1, 0), (1, 1)]) + place("rail_tunnel_portal", [(1, 2)])
    s += place("meadow", [(1, 3), (1, 4)], 1)
    # The far portal's mouth faces edge 4: place picks the first legal turn, one `rotate` steps to it.
    s += [
        {"cmd": "select_tile", "id": "rail_tunnel_portal"},
        {"cmd": "hover", "q": 1, "r": 5},
        {"cmd": "wait", "frames": 3},
        {"cmd": "rotate", "dir": "cw"},
        {"cmd": "wait", "frames": 3},
        {"cmd": "place", "q": 1, "r": 5},
    ]
    return s + place("rail_straight", [(1, 6), (1, 7)])


# Trains start where the track has risen, and a tile rises once its pack is in, which takes wall time:
# every pack loads before the first tile is placed, so the same script gives the same trains.
PACKS = [{"cmd": "select_tile", "id": t} for t in ("rail_station", "forest", "oak", "windmill", "farm", "wheat_field")]
PACKS += [{"cmd": "wait", "frames": 900}]
HOLD = [{"cmd": "hover", "q": 12, "r": -12}, {"cmd": "wait", "frames": 240}]


def wait(n):
    return [{"cmd": "wait", "frames": n}]


def look(yaw, pitch=-3):
    return {"cmd": "ride_look", "yaw": yaw, "pitch": pitch}


def hour(h):
    return {"cmd": "set_time_of_day", "hour": h, "auto": False, "speed": None}


def ride(on):
    return {"cmd": "ride", "on": on}


# Frames of one scouting step: the dump and its `wait 29`.
STEP = 31


class Script:
    """A world, then commands at scouting steps: `at(i)` waits until step `i` of the scouting run."""

    def __init__(self, world):
        self.s = PACKS + world + HOLD + [{"cmd": "walk", "on": True, "pointer_lock": None}]
        self.t = 0

    def do(self, *cmds):
        for c in cmds:
            self.s.append(c)
            self.t += c["frames"] + 1 if c["cmd"] == "wait" else 1
        return self

    def at(self, i):
        n = round(i * STEP) - self.t - 1
        assert n >= 0, f"step {i} is {-n} frames ago"
        return self.do(*wait(n))

    def shot(self, name):
        return self.do({"cmd": "screenshot", "name": name}, {"cmd": "dump_state", "name": name})

    def stand(self, x, z, heading):
        return self.do({"cmd": "walk_to", "x": x, "z": z, "heading": heading, "pitch": -4})


def loop():
    s = Script(loop_world())
    # Train 0 stands at the station from step 15 to 30, its engine at x -22; the platform is north of
    # the track, on the engine's right. Its brake third runs second, so it boards at the engine.
    s.stand(-20.5, -27.4, 215).at(18).shot("ride-platform")
    s.do(ride(True)).do(*wait(4)).shot("ride-station")
    s.do(look(75)).do(*wait(4)).shot("ride-station-right")
    s.do(look(0))
    # The first bend, eight frames a third of a second apart.
    s.at(40)
    for i in range(8):
        s.shot(f"ride-bend-{i}").do(*wait(19))
    s.at(57).shot("ride-open")
    s.do(look(70)).do(*wait(4)).shot("ride-open-right").do(look(0))
    s.at(77).do(hour(18.4)).do(*wait(30)).shot("ride-dusk")
    s.at(87).do(hour(22.0)).do(*wait(30)).shot("ride-night")
    s.at(100).do(hour(12.0))
    # Back at the station: off onto the platform.
    s.at(124).do(ride(False)).do(*wait(20)).shot("ride-off-platform")
    # Train 1 has its brake third last: it boards at the veranda from the platform's east end.
    s.stand(-4.8, -27.0, 200).at(168).do(ride(True)).do(*wait(4)).shot("ride-veranda-station")
    s.do(look(115)).do(*wait(4)).shot("ride-veranda-platform").do(look(180))
    s.at(197).shot("ride-veranda-bend")
    s.at(207).shot("ride-veranda-open")
    return s.s


def viaduct():
    s = Script(viaduct_world())
    # Beside the straight at (0, -1), whose trains run west along z = -24 and do not stop.
    spot = (-12.4, -19.9, 305)
    s.stand(*spot).at(77).shot("ride-boarding-moving").do(ride(True)).do(*wait(4)).shot("ride-boarded")
    s.at(91).shot("ride-viaduct-engine")
    s.do(look(75)).do(*wait(4)).shot("ride-viaduct-right")
    s.do(ride(False)).do(*wait(4)).shot("ride-viaduct-refused").do(look(0))
    s.at(101).do(ride(False)).do(*wait(4)).shot("ride-off-hill")
    s.stand(*spot).at(105).do(ride(True)).do(*wait(4))
    s.at(120).shot("ride-veranda-viaduct")
    return s.s


def tunnel():
    s = Script(tunnel_world())
    # Engine ends face the line's start, so outbound the veranda of train 1 leads.
    s.stand(51.2, 35.2, 300).at(40).shot("ride-line").do(ride(True)).do(*wait(4))
    s.at(50).shot("ride-tunnel-mouth")
    s.at(65).shot("ride-tunnel-veranda")
    s.do(ride(False)).do(*wait(4)).shot("ride-tunnel-refused")
    s.at(75).shot("ride-tunnel-end")
    # Both trains stand at the far end; back through on train 0's engine.
    s.at(117).do(ride(False)).do(*wait(4)).stand(108.2, 134.0, 300).do(*wait(20)).do(ride(True))
    s.at(140).shot("ride-tunnel-engine-mouth")
    s.at(142.8).shot("ride-tunnel-engine-under")
    s.at(152).shot("ride-tunnel-engine")
    return s.s


def scout(world, n=260):
    s = PACKS + world + HOLD + [{"cmd": "walk", "on": True, "pointer_lock": None}]
    for i in range(n):
        s += [{"cmd": "dump_state", "name": f"scout-{i:03d}"}, *wait(29)]
    return s


def write(path, s):
    path.write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in s + [{"cmd": "exit"}]) + "\n]\n")
    print(f"wrote {path} ({len(s) + 1} commands)")


def main():
    if "--scout" in sys.argv:
        out = Path(sys.argv[sys.argv.index("--scout") + 1])
        for name, world in (("loop", loop_world), ("viaduct", viaduct_world), ("tunnel", tunnel_world)):
            write(out / f"scout-{name}.json", scout(world()))
        return
    for name, build in (("loop", loop), ("viaduct", viaduct), ("tunnel", tunnel)):
        write(HERE / f"ride-{name}.json", build())


if __name__ == "__main__":
    main()
