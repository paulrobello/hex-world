#!/usr/bin/env python3
"""Writes the scripts behind the arch joint stills: rail.json, rail-lone.json, road.json, road-settled.json and ride.json.

Each is run twice from the same cameras, on the portals before and after the fix, with
`make shots-piece SCRIPT=docs/checkpoints/tunnel-arch-joints/<name>.json OUT=<dir>
ARGS="--scenario play --clock fixed --water_clock fixed"`.

The fixed cameras stand in photo mode opened from walk mode: it draws the sky (the orbit camera has a dark
backdrop, against which an open joint hardly shows) and no slot outlines, and it opens before the first train
or car appears, which then never do. `rail` and `road` place their tunnel at once; `road-settled` places the far portal after the cover has
settled, and shoots the incomplete tunnel first. `rail-lone` has one rail portal, on its own and then under a cover with no far
portal. `ride` boards the train of the ride-train checkpoint.

Usage: python3 docs/checkpoints/tunnel-arch-joints/make_shots.py (from the repo root)."""

import importlib.util
import json
import math
from pathlib import Path

HERE = Path(__file__).parent
SPACING = 27.7128
FACE = {"rail": 7.856, "road": 11.656}  # the wall's face from the portal's centre (m)
CROWN = {"rail": 5.0, "road": 3.15}
HALF = {"rail": 2.6, "road": 3.9}

_spec = importlib.util.spec_from_file_location("ride_shots", HERE.parent / "ride-train" / "make_shots.py")
ride_shots = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ride_shots)


def world(q, r):
    return SPACING * (q + r / 2), 24.0 * r


def wait(n):
    return [{"cmd": "wait", "frames": n}]


def shot(name):
    return [{"cmd": "screenshot", "name": name}, {"cmd": "dump_state", "name": name}]


class Portal:
    """A portal at centre `c` whose tunnel runs along the unit vector `d`; points are (x along d, s across, h)."""

    def __init__(self, kind, c, d):
        self.kind, self.c, self.d = kind, c, d

    def at(self, x, s, h):
        (cx, cz), (dx, dz) = self.c, self.d
        return [round(cx + dx * x - dz * s, 3), h, round(cz + dz * x + dx * s, 3)]

    def cam(self, name, eye, look):
        """eye and look with x measured from the wall's face."""
        f = FACE[self.kind]
        a, b = (self.at(f + p[0], p[1], p[2]) for p in (eye, look))
        return [{"cmd": "camera", "pos": a, "look_at": b}, *wait(40), *shot(name)]

    def front(self, tag):
        return self.cam(f"{tag}-front", (-8.0, 0.6, 2.2), (0.0, 0.0, CROWN[self.kind] * 0.62))

    def under(self, tag):
        c, a = CROWN[self.kind], HALF[self.kind]
        return self.cam(f"{tag}-under", (0.9, 0.2, 1.7), (-0.05, a * 0.5, c * 0.93))

    def outside(self, tag):
        c, a = CROWN[self.kind], HALF[self.kind]
        return (self.front(tag) + self.cam(f"{tag}-oblique", (-4.5, -2.4, 1.8), (0.0, a * 0.75, c * 0.8))
                + self.cam(f"{tag}-close", (-1.7, 0.3, 1.7), (0.0, a * 0.55, c * 0.95)))

    def inside(self, tag):
        return self.under(tag) + self.cam(f"{tag}-out", (5.0, -0.8, 1.7), (0.0, 0.3, CROWN[self.kind] * 0.66))


def lens(fov):
    return [{"cmd": "photo", "dof": "off", "fov": fov, "pause_agents": True}, *wait(10)]


def camera_on():
    """The free camera under the walker's sky, at walk mode's 60 degree lens, with the agents held."""
    return [{"cmd": "walk", "on": True, "pointer_lock": None}, *wait(2), {"cmd": "toggle", "what": "photo"}, *wait(2), *lens(60.0)]


def camera_off():
    return [{"cmd": "toggle", "what": "photo"}, *wait(2), {"cmd": "walk", "on": False, "pointer_lock": None}, *wait(2)]


def lod(n):
    return [{"cmd": "debug", "force_lod": n}, *wait(20)]


def lods(p, tag):
    s = []
    for n in ("1", "2"):
        s += lod(n) + p.front(f"{tag}-lod{n}") + p.under(f"{tag}-lod{n}")
    return s + lod("auto")


def handover(p, tag):
    """The LOD handovers, whose distances run from the tile's centre: LOD0 fades to LOD1 over 145 to 155 m, LOD1
    to LOD2 over 395 to 405 m. One camera on the middle of each band with either LOD forced, at the play lens and
    at photo mode's longest (15 degrees), then what the game itself draws on each side of the first band."""
    c = CROWN[p.kind]

    def at(metres):
        rise = 0.1 * metres
        x = -math.sqrt(metres**2 - rise**2)
        return [{"cmd": "camera", "pos": p.at(x, 0.0, rise), "look_at": p.at(FACE[p.kind], 0.0, c * 0.6)}, *wait(40)]

    s = lens(45.0)
    for metres, lo in ((150.0, 0), (400.0, 1)):
        s += at(metres)
        for n in (lo, lo + 1):
            s += lod(str(n)) + shot(f"{tag}-{metres:.0f}m-lod{n}")
        s += lens(15.0) + wait(30)
        for n in (lo, lo + 1):
            s += lod(str(n)) + shot(f"{tag}-{metres:.0f}m-tele-lod{n}")
        s += lens(45.0) + wait(30)
    s += lod("auto")
    for metres in (144.0, 150.0, 156.0):
        s += at(metres) + shot(f"{tag}-{metres:.0f}m-game")
    return s


def rail():
    a, b = world(1, 2), world(1, 5)
    n = math.dist(a, b)
    d = ((b[0] - a[0]) / n, (b[1] - a[1]) / n)
    pa, pb = Portal("rail", a, d), Portal("rail", b, (-d[0], -d[1]))
    s = ride_shots.PACKS + ride_shots.tunnel_world() + camera_on() + wait(900)
    s += pa.outside("rail-shade") + pa.inside("rail-shade") + pb.outside("rail-sun") + pb.inside("rail-sun")
    # The engine seat's eye as it passes under each mouth, without the train in the way.
    for tag, p in (("shade", pa), ("sun", pb)):
        s += p.cam(f"rail-{tag}-seat", (-0.75, 0.0, 3.91), (9.0, 0.0, 3.4)) + p.cam(f"rail-{tag}-seat-up", (-0.5, 0.0, 3.91), (0.1, 0.9, 5.0))
    return s + lods(pa, "rail-shade") + lods(pb, "rail-sun") + handover(pb, "rail-sun")


def rail_lone():
    """One rail portal with its track, then the same with the cover over an unfinished tunnel."""
    a, b = world(1, 2), world(1, 5)
    n = math.dist(a, b)
    p = Portal("rail", a, ((b[0] - a[0]) / n, (b[1] - a[1]) / n))
    s = ride_shots.PACKS + ride_shots.place("rail_straight", [(1, 0), (1, 1)]) + ride_shots.place("rail_tunnel_portal", [(1, 2)])
    s += camera_on() + wait(900) + p.outside("rail-lone") + p.under("rail-lone") + camera_off()
    s += ride_shots.place("meadow", [(1, 3), (1, 4)], 1) + camera_on() + wait(900)
    return s + p.outside("rail-incomplete") + p.under("rail-incomplete")


def road_world():
    """The elevation checkpoint's world without the houses at the road's ends: they stand in the long views."""
    s = [c for c in json.loads((HERE.parent / "elevation" / "smoke.json").read_text()) if c["cmd"] != "exit"]
    ends = [i for i, c in enumerate(s) if c["cmd"] == "place" and (c["q"], c["r"]) in ((0, 2), (6, 2))]
    assert len(ends) == 2 and all(s[i - 1] == {"cmd": "select_tile", "id": "house_cluster"} for i in ends)
    return [c for i, c in enumerate(s) if i not in ends and i + 1 not in ends]


def road_cameras(tag, forced=False):
    pa, pb = Portal("road", world(2, 2), (1.0, 0.0)), Portal("road", world(4, 2), (-1.0, 0.0))
    s = pa.outside(f"{tag}-shade") + pa.inside(f"{tag}-shade") + pb.outside(f"{tag}-sun") + pb.inside(f"{tag}-sun")
    # The bore from its middle toward each mouth, from outside above, and along its side.
    s += pa.cam(f"{tag}-bore-to-sun", (10.0, 1.0, 1.7), (30.0, 0.0, 1.7)) + pb.cam(f"{tag}-bore-to-shade", (10.0, 1.0, 1.7), (30.0, 0.0, 1.7))
    s += pa.cam(f"{tag}-overview", (-22.0, -26.0, 20.0), (15.0, 0.0, 2.0)) + pb.cam(f"{tag}-overview-back", (-22.0, 26.0, 20.0), (15.0, 0.0, 2.0))
    s += pa.cam(f"{tag}-top", (0.0, 9.0, 9.0), (14.0, 0.0, 4.0))
    return s + (lods(pa, f"{tag}-shade") + lods(pb, f"{tag}-sun") + handover(pb, f"{tag}-sun") if forced else [])


def road():
    return ride_shots.PACKS + road_world() + camera_on() + wait(900) + road_cameras("road", True)


def road_settled():
    """The far portal and the road beyond it come after everything else has settled."""
    s, late = [], []
    cmds = road_world()
    for sel, put in zip(cmds, cmds[1:]):
        if put.get("cmd") == "place" and (put["q"], put["r"]) in ((4, 2), (5, 2)):
            late += [sel, put]
    s = [c for c in cmds if not any(c is x for x in late)]
    out = ride_shots.PACKS + s + camera_on() + wait(1200)
    pa = Portal("road", world(2, 2), (1.0, 0.0))
    out += pa.outside("road-incomplete") + pa.under("road-incomplete")
    return out + camera_off() + late + camera_on() + wait(900) + road_cameras("road-settled")


def ride():
    """ride-tunnel.json up to the veranda's mouth, then the engine passing under the arch frame by frame."""
    s = ride_shots.Script(ride_shots.tunnel_world())
    s.stand(51.2, 35.2, 300).at(40).do(ride_shots.ride(True)).do(*wait(4))
    s.at(50).shot("ride-veranda-mouth")
    s.at(117).do(ride_shots.ride(False)).do(*wait(4)).stand(108.2, 134.0, 300).do(*wait(20)).do(ride_shots.ride(True))
    s.at(140).shot("ride-engine-mouth")
    s.at(141.9)
    for i in range(10):
        s.shot(f"ride-engine-{i}").do(*wait(2))
    return s.s


def main():
    for name, build in (("rail", rail), ("rail-lone", rail_lone), ("road", road), ("road-settled", road_settled), ("ride", ride)):
        s = build() + [{"cmd": "exit"}]
        (HERE / f"{name}.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in s) + "\n]\n")
        print(f"{name}: {len(s)} commands, {sum(c['cmd'] == 'screenshot' for c in s)} stills")


if __name__ == "__main__":
    main()
