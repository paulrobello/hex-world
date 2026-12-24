#!/usr/bin/env python3
"""Writes the scripts behind these stills: rail-line.json, rail-play.json, rail-viaduct.json, rail-tunnel.json, road.json,
road-long.json, road-settled.json and road-lone.json.

Each is run twice from the same cameras, on the pieces before and after the fixes, with
`make shots-piece SCRIPT=docs/checkpoints/rail-lod-and-tunnel-ring/<name>.json OUT=<dir>
ARGS="--scenario play --clock fixed --water_clock fixed"`.

The worlds and the free camera are those of the tunnel-arch-joints checkpoint. `rail-line` lays every rail piece
that stands on the ground in one line and `rail-viaduct` the three viaducts; each piece is seen along the track from the
middle of both LOD handovers (150 and 400 m), at 8 degrees (the lowest the orbit camera goes) and at 45, with either LOD
forced. No pack is loaded ahead there: run them with `HEXW_PACK_READY_FRAMES=300`, so the tiles stay hidden until the
camera holds the agents and no train ever stands on the track. `measure.py` reads the stills.

Usage: python3 docs/checkpoints/rail-lod-and-tunnel-ring/make_shots.py (from the repo root)."""

import importlib.util
import json
import math
from pathlib import Path

HERE = Path(__file__).parent
_spec = importlib.util.spec_from_file_location("arch_shots", HERE.parent / "tunnel-arch-joints" / "make_shots.py")
arch = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(arch)
place, wait, shot, lens = arch.ride_shots.place, arch.wait, arch.shot, arch.lens
SETTLE = {"rail-line": 300, "rail-viaduct": 300, "rail-tunnel": 300, "road": 300, "road-lone": 300, "road-long": 100}


def lod(n):
    return arch.lod(n)


def settle(frames):
    """Frames to wait after a change of LOD. Temporal anti-aliasing blends in as little as 1.5% of a frame, so after the
    default 20 a still can hold 74% of the LOD drawn before; after 300 it holds 1%."""
    arch.lod = lambda n: [{"cmd": "debug", "force_lod": n}, *wait(frames)]

LINE = [("rail_bend_60", -2), ("rail_station", -1), ("rail_straight", 0), ("rail_straight", 1), ("rail_road_crossing", 2),
        ("rail_straight", 3), ("rail_junction", 4), ("rail_straight", 5), ("river_rail_bridge", 6), ("rail_straight", 7),
        ("rail_bend_120", 8)]
# (name, column in LINE, the side the camera stands on: +1 to the east, looking west along the track).
LINE_VIEWS = [("bend60", -2, 1), ("station", -1, 1), ("straight", 1, 1), ("crossing", 2, 1), ("junction", 4, 1), ("bridge", 6, 1),
              ("bend120", 8, -1)]
VIADUCTS = [(1, 2), (2, 6), (3, 10)]  # deck level, column


def orbit(target, metres, pitch, yaw):
    """The camera `metres` from `target` at `pitch` degrees up, `yaw` degrees from east toward south."""
    p, y = math.radians(pitch), math.radians(yaw)
    pos = [target[0] + metres * math.cos(p) * math.cos(y), target[1] + metres * math.sin(p), target[2] + metres * math.cos(p) * math.sin(y)]
    return [{"cmd": "camera", "pos": [round(v, 3) for v in pos], "look_at": [round(v, 3) for v in target]}, *wait(40)]


def pair(name, target, yaw, pitches=(("low", 8.0), ("high", 45.0)), handovers=((150, 0), (400, 1))):
    s = []
    for metres, lo in handovers:
        for tag, pitch in pitches:
            s += orbit(target, metres, pitch, yaw)
            for n in (lo, lo + 1):
                s += lod(str(n)) + shot(f"{name}-{metres}m-{tag}-lod{n}")
    return s


def rail_line_world():
    return [c for t, q in sorted(LINE, key=lambda i: (abs(i[1]), i[1])) for c in place(t, [(q, -1)])]


def rail_line():
    s = rail_line_world()
    s += arch.camera_on() + lens(15.0) + wait(1500)
    for name, q, side in LINE_VIEWS:
        x, z = arch.world(q, -1)
        s += pair(name, (x, 0.3, z), 0.0 if side > 0 else 180.0)
    x, z = arch.world(1, -1)
    s += pair("straight-across", (x, 0.3, z), 90.0) + pair("straight-diagonal", (x, 0.3, z), 45.0)
    return s


def rail_play():
    """What the game itself draws, at the play lens: a normal view, then the camera moving out through both handovers."""
    s = rail_line_world() + arch.camera_on() + lens(45.0) + wait(1500)
    x, z = arch.world(3, -1)
    for metres in (60, 140, 150, 160, 250, 390, 410):
        s += orbit((x, 0.3, z), metres, 20.0, 35.0) + wait(300) + shot(f"line-{metres}m-game")
    return s


def rail_viaduct():
    s = place("meadow", [(q, 0) for q in range(1, 12)], 0)
    for level, q in VIADUCTS:
        s += place("rail_straight", [(q - 1, -1), (q + 1, -1)], level) + place(f"rail_viaduct_l{level}", [(q, -1)], 0)
    s += arch.camera_on() + lens(15.0) + wait(1500)
    for level, q in VIADUCTS:
        x, z = arch.world(q, -1)
        s += pair(f"viaduct{level}", (x, 4.0 * level + 0.3, z), 0.0)
    return s


def rail_tunnel():
    s = arch.ride_shots.PACKS + arch.ride_shots.tunnel_world() + arch.camera_on() + wait(900)
    a, b = arch.world(1, 2), arch.world(1, 5)
    n = math.dist(a, b)
    d = ((b[0] - a[0]) / n, (b[1] - a[1]) / n)
    p = arch.Portal("rail", b, (-d[0], -d[1]))
    # Down into the mouth, where the bore's own track shows, and from the driver's seat height.
    s += p.front("rail-sun") + p.under("rail-sun") + arch.handover(p, "rail-sun")
    return s + lens(60.0) + p.cam("rail-sun-seat", (-0.75, 0.0, 3.91), (9.0, 0.0, 3.4))


def road_cameras(p, tag):
    s = p.outside(tag) + p.inside(tag)
    # Close on the place where the ring was, from both sides, then square up from the passage.
    s += p.cam(f"{tag}-ring-left", (-2.0, 1.8, 1.7), (1.4, -3.2, 1.6)) + p.cam(f"{tag}-ring-right", (-2.0, -1.8, 1.7), (1.4, 3.2, 1.6))
    return s + p.cam(f"{tag}-ring-crown", (0.9, 0.0, 1.7), (2.2, 0.4, 3.15)) + p.cam(f"{tag}-ring-from-bore", (7.0, 1.5, 1.7), (1.0, -3.0, 1.7))


def road():
    s = arch.ride_shots.PACKS + arch.road_world() + arch.camera_on() + wait(900)
    pa, pb = arch.Portal("road", arch.world(2, 2), (1.0, 0.0)), arch.Portal("road", arch.world(4, 2), (-1.0, 0.0))
    for p, tag in ((pa, "road-shade"), (pb, "road-sun")):
        s += road_cameras(p, tag)
        for n in ("1", "2"):
            s += lod(n) + p.front(f"{tag}-lod{n}") + p.outside(f"{tag}-lod{n}")[len(p.front(tag)):] + p.under(f"{tag}-lod{n}")
        s += lod("auto")
    s += pa.cam("road-bore-to-sun", (10.0, 1.0, 1.7), (30.0, 0.0, 1.7)) + pb.cam("road-bore-to-shade", (10.0, 1.0, 1.7), (30.0, 0.0, 1.7))
    s += pa.cam("road-overview", (-22.0, -26.0, 20.0), (15.0, 0.0, 2.0)) + arch.handover(pb, "road-sun")
    # Between the two handovers the portal and the bore behind it are at different LODs.
    s += lens(15.0) + wait(30)
    for metres in (125, 135, 142, 375, 385):
        c = pb.at(arch.FACE["road"], 0.0, 1.6)
        s += [{"cmd": "camera", "pos": pb.at(-math.sqrt(metres**2 - (0.1 * metres) ** 2), 0.0, 0.1 * metres), "look_at": c}, *wait(40),
              *shot(f"road-sun-{metres}m-tele-game")]
    return s


def road_settled():
    """The far portal comes after the rest has settled: the unfinished tunnel first, then the same portal in the finished one."""
    s, late, cmds = [], [], arch.road_world()
    for sel, put in zip(cmds, cmds[1:]):
        if put.get("cmd") == "place" and (put["q"], put["r"]) in ((4, 2), (5, 2)):
            late += [sel, put]
    s = arch.ride_shots.PACKS + [c for c in cmds if not any(c is x for x in late)] + arch.camera_on() + wait(1200)
    pa = arch.Portal("road", arch.world(2, 2), (1.0, 0.0))
    s += road_cameras(pa, "road-incomplete") + arch.camera_off() + late + arch.camera_on() + wait(900)
    s += pa.outside("road-settled")
    return s + arch.camera_off() + [{"cmd": "bulldoze", "q": 5, "r": 2}, {"cmd": "bulldoze", "q": 4, "r": 2}] + arch.camera_on() + wait(900) + pa.outside("road-reopened")


def road_lone():
    # A straight at (1, 0) runs toward (1, 1), so the portal there faces it (rotation 1 in the state dump).
    a, b = arch.world(1, 0), arch.world(1, 1)
    n = math.dist(a, b)
    s = arch.ride_shots.PACKS + place("road_straight", [(1, 0)]) + place("road_tunnel_portal", [(1, 1)]) + arch.camera_on() + wait(900)
    p = arch.Portal("road", b, ((b[0] - a[0]) / n, (b[1] - a[1]) / n))
    for n in ("0", "1", "2"):
        s += lod(n) + p.outside(f"road-lone-lod{n}") + p.under(f"road-lone-lod{n}") + p.cam(f"road-lone-lod{n}-behind", (12.0, 3.0, 3.0), (2.2, 0.0, 1.6))
    return s


def road_long():
    """A road tunnel under two cover cells: each bore piece meets a portal at one end and the other piece at its other end."""
    names = {"rail_straight": "road_straight", "rail_tunnel_portal": "road_tunnel_portal"}
    s = arch.ride_shots.PACKS + [{**c, "id": names.get(c["id"], c["id"])} if "id" in c else c for c in arch.ride_shots.tunnel_world()]
    s += arch.camera_on() + wait(900)
    a, b = arch.world(1, 2), arch.world(1, 5)
    n = math.dist(a, b)
    d = ((b[0] - a[0]) / n, (b[1] - a[1]) / n)
    pa, pb = arch.Portal("road", a, d), arch.Portal("road", b, (-d[0], -d[1]))
    ends = ((pa, "road-long-a"), (pb, "road-long-b"))
    for m in ("0", "1", "2"):
        s += lod(m)
        for p, tag in ends:
            s += p.outside(f"{tag}-lod{m}")[len(p.front(tag)):] + p.cam(f"{tag}-lod{m}-from-bore", (7.0, 1.5, 1.7), (1.0, -3.0, 1.7))
        # The joint between the two bore pieces, 29.9 m behind the face of portal a.
        s += pa.cam(f"road-long-joint-lod{m}", (25.0, 1.5, 1.7), (30.0, -3.5, 2.0))
    return s


def main():
    for name, build in (("rail-line", rail_line), ("rail-viaduct", rail_viaduct), ("rail-tunnel", rail_tunnel), ("road", road),
                        ("road-settled", road_settled), ("road-lone", road_lone), ("rail-play", rail_play), ("road-long", road_long)):
        settle(SETTLE.get(name, 20))
        s = build() + [{"cmd": "exit"}]
        (HERE / f"{name}.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in s) + "\n]\n")
        print(f"{name}: {len(s)} commands, {sum(c['cmd'] == 'screenshot' for c in s)} stills")


if __name__ == "__main__":
    main()
