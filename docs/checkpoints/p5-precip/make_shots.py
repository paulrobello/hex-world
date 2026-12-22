#!/usr/bin/env python3
"""Writes the P5 precipitation review scripts (`make shots-precip`) and checks every camera.

`precip-world.json` loads the saved 2,066-tile world (`docs/perf/post-arc001-2026-10-16/
local-world.hexworld`: rivers and forest, a town of houses and roads with driving and parked cars,
beach and sea; every tile on level 0) in photo mode (DOF off, agents running) at noon and shoots:
the town overview under clear, rain 0.6, rain 1.0 and winter snow 0.6 with snow lying; a horizon
view under clear, fog 0.6 and a storm; and close-ups of the river and the sea dry and in rain (the
rings), road and meadow dry and wet, and the houses, the road with its cars (PQ-A) and the river
under winter snow.
`precip-lightning.json` shoots the horizon view frame by frame over one storm lightning pulse,
predicted from the pulse schedule. `precip-tunnel.json` builds the elevation checkpoint's
world and looks into its road tunnel's east mouth, and out of the bore from inside, in heavy rain.

Cameras are aimed with the engine's own hex placement (`hex_core::Axial::to_world`, pointy-top,
16 m radius: x = 16 sqrt(3) (q + r / 2), z = 24 r) over the save's own tile list
(`world-tiles.json`, from a state dump of the loaded save). Each camera is ray-cast against that
list before anything is written: its target cell must hold the named tile, and no ray in a 64x40
grid over the frame may land on one of the save's 41 empty cells (drawn as black hexes) or past the
world's edge where the frame is meant to be all world. Run: python3 make_shots.py
"""

from __future__ import annotations

import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
ROOT = HERE.parents[2]
RADIUS = 16.0
WORLD_RADIUS = 26
FOV = math.pi / 4  # Bevy's default perspective, and photo mode's 45 degrees
ASPECT = 1280 / 800
# The script starts on the frame the scene is ready (docs/agent-operability.md, Scripts); with
# --clock fixed every frame is 1/60 s of game time, and a held capture adds none.
SCRIPT_START_FRAME = 120
# A camera lower than this over a forest or house cell stands inside the trees or the roofs.
TALL = 30.0
LIGHTNING_SEED = 0x5707
LIGHTNING_GAP = 8.0
LIGHTNING_RISE = 0.06
LIGHTNING_FADE = 0.3
LIGHTNING_RATE = 0.7
U64 = (1 << 64) - 1


def to_world(q: int, r: int) -> tuple[float, float]:
    """`hex_core::Axial::to_world(HEX_RADIUS)` (crates/hex-core/src/axial.rs)."""
    return RADIUS * math.sqrt(3) * (q + r / 2), RADIUS * 1.5 * r


def to_axial(x: float, z: float) -> tuple[int, int]:
    """The cell under world (x, z): the inverse of `to_world`, cube-rounded."""
    qf = (math.sqrt(3) / 3 * x - z / 3) / RADIUS
    rf = (2 / 3 * z) / RADIUS
    sf = -qf - rf
    q, r, s = round(qf), round(rf), round(sf)
    dq, dr, ds = abs(q - qf), abs(r - rf), abs(s - sf)
    if dq > dr and dq > ds:
        q = -r - s
    elif dr > ds:
        r = -q - s
    return q, r


def tiles() -> dict[tuple[int, int], str]:
    return {(q, r): t for q, r, t in json.loads((HERE / "world-tiles.json").read_text())}


TILES = tiles()


def in_world(q: int, r: int) -> bool:
    return max(abs(q), abs(r), abs(q + r)) <= WORLD_RADIUS


def census(pos: list[float], at: list[float], nx: int = 64, ny: int = 40) -> dict[str, float]:
    """Share of a camera's frame on each tile family, `hole`, `edge` (past the world) and `sky`."""
    f = [at[i] - pos[i] for i in range(3)]
    n = math.sqrt(sum(c * c for c in f))
    f = [c / n for c in f]
    rt = [-f[2], 0.0, f[0]]
    n = math.sqrt(rt[0] ** 2 + rt[2] ** 2)
    rt = [c / n for c in rt]
    up = [rt[1] * f[2] - rt[2] * f[1], rt[2] * f[0] - rt[0] * f[2], rt[0] * f[1] - rt[1] * f[0]]
    th = math.tan(FOV / 2)
    out: dict[str, float] = {}
    for j in range(ny):
        for i in range(nx):
            u = (2 * (i + 0.5) / nx - 1) * th * ASPECT
            v = (1 - 2 * (j + 0.5) / ny) * th
            d = [f[k] + rt[k] * u + up[k] * v for k in range(3)]
            if d[1] >= -1e-4:
                key = "sky"
            else:
                t = -pos[1] / d[1]
                q, r = to_axial(pos[0] + d[0] * t, pos[2] + d[2] * t)
                tile = TILES.get((q, r))
                key = "edge" if not in_world(q, r) else "hole" if tile is None else tile.split("_")[0]
            out[key] = out.get(key, 0.0) + 1 / (nx * ny)
    return {k: round(v, 3) for k, v in sorted(out.items(), key=lambda kv: -kv[1])}


def checked(pos: list[float], at: list[float], where: str, hole: float = 0.0, edge: float = 0.0,
            **need: float) -> dict:
    """The `camera` command, after the frame's census: at most `hole` and `edge` of it on empty
    cells and past the world, and each family in `need` at least its share."""
    c = census(pos, at)
    problems = [f"{k} {c.get(k, 0)} < {v}" for k, v in need.items() if c.get(k, 0) < v]
    under = TILES.get(to_axial(pos[0], pos[2]), "")
    if pos[1] < TALL and under.split("_")[0] in ("forest", "house"):
        problems.append(f"the eye stands {pos[1]:.0f} m up over {under}")
    problems += [f"{k} {c.get(k, 0)} > {v}" for k, v in (("hole", hole), ("edge", edge)) if c.get(k, 0) > v]
    assert not problems, f"camera {where}: {problems}; {c}"
    return {"cmd": "camera", "pos": [round(v, 2) for v in pos], "look_at": [round(v, 2) for v in at]}


def orbit(q: int, r: int, yaw: float, pitch: float, dist: float, tile: str, **need: float) -> dict:
    """A camera `dist` m from cell (q, r)'s centre at `yaw` and `pitch` (degrees), looking at that
    centre, which must hold `tile`. No ray may land on an empty cell or past the world."""
    assert TILES.get((q, r)) == tile, f"({q}, {r}) is {TILES.get((q, r))}, not {tile}"
    x, z = to_world(q, r)
    p, y = math.radians(pitch), math.radians(yaw)
    pos = [x + math.cos(p) * math.sin(y) * dist, math.sin(p) * dist, z + math.cos(p) * math.cos(y) * dist]
    return checked(pos, [x, 0.0, z], f"on ({q}, {r}) {tile}", **need)


def horizon(q: int, r: int, tile: str, yaw: float, height: float, down: float, **need: float) -> dict:
    """A camera `height` m over cell (q, r) (which must hold `tile`), looking toward `yaw` (degrees,
    0 toward +z) `down` degrees below the horizon. Its far rows may run past the world."""
    assert TILES.get((q, r)) == tile, f"({q}, {r}) is {TILES.get((q, r))}, not {tile}"
    x, z = to_world(q, r)
    y, d = math.radians(yaw), math.radians(down)
    pos = [x, height, z]
    at = [x - math.sin(y) * math.cos(d) * 100, height - math.sin(d) * 100, z - math.cos(y) * math.cos(d) * 100]
    return checked(pos, at, f"over ({q}, {r}) {tile}", edge=0.08, **need)


# The town around its roads, with the river beside it. The save's empty cells lie in a band
# between the town and the coast, so the sea and the beach have their own close-ups.
OVERVIEW = orbit(-18, 11, 240, 36, 120, "meadow", house=0.12, road=0.15, river=0.1)
# Low over the town's north-west corner toward its houses, roads and river, with the sky above,
# for the storm and the fog.
HORIZON = horizon(-21, 7, "meadow", 210, 25, 11, sky=0.25, house=0.15, river=0.1, road=0.05)
RIVER = orbit(-20, 2, 240, 35, 24, "river_straight", river=0.7, meadow=0.15)
# Low over the shallows, so the rain rings (up to 0.5 m across, on the water's detail normal) read.
SEA = orbit(6, -2, 0, 35, 6, "ocean", ocean=0.9)
GROUND = orbit(-10, 16, 180, 30, 32, "road_straight", road=0.4, meadow=0.4)
ROOFS = orbit(-9, 13, 210, 45, 38, "house_cluster", house=0.5)


def unit_hash(seed: int) -> float:
    """`hex_render::config::unit_hash`."""
    z = (seed + 0x9E3779B97F4A7C15) & U64
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & U64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & U64
    z ^= z >> 31
    return (z >> 40) / float(1 << 24)


def next_pulse(after: float) -> float:
    """The start (s of game time) of the first full-storm lightning pulse after `after`: the slot
    schedule of `hex_render::hooks::lightning_flash` with `LIGHTNING_SEED`."""
    slot = int(after // (2 * LIGHTNING_GAP))
    while True:
        bits = ((slot << 16) & U64) ^ ((LIGHTNING_SEED * 0x9E3779B9) & U64)
        if unit_hash(bits ^ 0x11A7000000000001) < LIGHTNING_RATE:
            span = LIGHTNING_GAP - LIGHTNING_RISE - LIGHTNING_FADE
            start = slot * 2 * LIGHTNING_GAP + span * unit_hash(bits ^ 0x11A7000000000002)
            if start > after:
                return start
        slot += 1


def lightning_script() -> list[dict]:
    """A frame-by-frame burst over one storm lightning pulse. Under `--clock fixed` game time is
    the frame count over 60 from launch while no capture has held it (MiniMac: the `thunder` event
    of a pulse at 35.33 s came on frame 2,121), so this run captures nothing before the burst.
    The script starts on frame 120, each command takes a frame and `wait` N takes N + 1. The
    burst starts 2 frames before the pulse and runs 12 consecutive frames (a held capture adds no
    game time): the flash rises over 60 ms and fades over 300 ms."""
    s: list[dict] = [
        {"cmd": "toggle", "what": "photo"},
        {"cmd": "photo", "dof": "off", "pause_agents": False},
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        weather(**{**CLEAR, "storm": 1.0, "wetness": 1.0}, lightning=True, offset=[0, 0]),
        HORIZON,
    ]
    start_frame = SCRIPT_START_FRAME + len(s)
    pulse = next_pulse(30.0)
    s.append({"cmd": "wait", "frames": round(pulse * 60) - 2 - start_frame - 1})
    s += [{"cmd": "screenshot", "name": f"precip-flash-{i:02d}"} for i in range(12)]
    s += [{"cmd": "dump_state", "name": "precip-flash-state"}, {"cmd": "exit"}]
    return s


def shot(name: str, frames: int = 90) -> list[dict]:
    return [{"cmd": "wait", "frames": frames}, {"cmd": "screenshot", "name": name}]


def weather(**kw: float | bool) -> dict:
    return {"cmd": "set_weather", "wind": [0, 0], **kw}


CLEAR = dict(rain=0, snow=0, fog=0, storm=0, wetness=0)


def play_script() -> list[dict]:
    s: list[dict] = [
        {"cmd": "toggle", "what": "photo"},
        {"cmd": "photo", "dof": "off", "pause_agents": False},
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        weather(**CLEAR, cover=0.0, offset=[0, 0]),
        {"cmd": "wait", "frames": 300},
        {"cmd": "dump_state", "name": "precip-clear-state"},
        OVERVIEW, *shot("precip-clear"),
        HORIZON, *shot("precip-horizon-clear"),
        RIVER, *shot("precip-close-river-dry"),
        SEA, *shot("precip-close-sea-dry"),
        GROUND, *shot("precip-close-ground-dry"),
        # Rain 0.6, the surface soaked so the look does not depend on how long it rained.
        weather(**{**CLEAR, "rain": 0.6, "wetness": 1.0}),
        OVERVIEW, *shot("precip-rain-0.6", 120),
        weather(**{**CLEAR, "rain": 1.0, "wetness": 1.0}),
        OVERVIEW, *shot("precip-rain-1.0", 120),
        RIVER, *shot("precip-close-river-rings"),
        SEA, *shot("precip-close-sea-rings"),
        GROUND, *shot("precip-close-ground-wet"),
        {"cmd": "dump_state", "name": "precip-rain-state"},
        # Fog alone: from where the view meets the ground at fog 0.5 and up (owner PQ-E O1).
        weather(**{**CLEAR, "fog": 0.6}),
        HORIZON, *shot("precip-fog-0.6", 120),
        # Storm: rain at the storm's intensity, cover at least 0.85, lightning on.
        weather(**{**CLEAR, "storm": 1.0, "wetness": 1.0}, lightning=True),
        HORIZON, *shot("precip-storm", 120),
        OVERVIEW, *shot("precip-storm-overview", 60),
        {"cmd": "dump_state", "name": "precip-storm-state"},
        # Winter, snow 0.6 with snow lying: the town, the houses and the frozen river.
        weather(**CLEAR),
        {"cmd": "set_season", "season": "winter"},
        weather(**{**CLEAR, "snow": 0.6}, snow_lying=0.6),
        {"cmd": "wait", "frames": 300},
        OVERVIEW, *shot("precip-snow-0.6", 120),
        ROOFS, *shot("precip-close-roofs-snow"),
        GROUND, *shot("precip-close-ground-snow"),
        RIVER, *shot("precip-close-river-ice-snow"),
        {"cmd": "dump_state", "name": "precip-snow-state"},
        # Back to clear: the cover the weather raised comes back (PQ-B).
        weather(**{k: v for k, v in CLEAR.items() if k != "wetness"}),
        {"cmd": "wait", "frames": 2},
        {"cmd": "dump_state", "name": "precip-cleared-state"},
        {"cmd": "exit"},
    ]
    return s


def tunnel_script() -> list[dict]:
    """The elevation world's road tunnel runs west to east from the portal at (2, 2) to the one at
    (4, 2) (`play.tunnels`), its bore along z = 48 between x 94 and 128, floor 0, crown 3.15 m.
    The particle box is 30 m either side of the eye at High, so the mouth must be close."""
    src = json.loads((ROOT / "docs/checkpoints/elevation/elevation-shots.json").read_text())
    first_cam = next(i for i, c in enumerate(src) if c["cmd"] == "camera")
    build = [c for c in src[:first_cam] if c["cmd"] not in ("screenshot", "dump_state", "exit")]
    (ax, az), (bx, bz) = to_world(2, 2), to_world(4, 2)
    assert az == bz == 48.0 and round(ax) == 83 and round(bx) == 139
    mouth = {"cmd": "camera", "pos": [142.0, 2.2, 49.5], "look_at": [110.0, 1.6, 48.0]}
    # From inside the bore toward the east mouth, pitched down so the sunlit road past the
    # portal fills the opening: rain falls on it and none under the arch.
    inside = {"cmd": "camera", "pos": [116.0, 1.7, 48.0], "look_at": [150.0, -0.3, 48.0]}
    return [
        *build,
        {"cmd": "toggle", "what": "photo"},
        {"cmd": "photo", "dof": "off", "pause_agents": False},
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        {"cmd": "wait", "frames": 300},
        {"cmd": "dump_state", "name": "precip-tunnel-state"},
        mouth, *shot("precip-tunnel-dry"),
        weather(rain=1.0, wetness=1.0, cover=0.0),
        mouth, *shot("precip-tunnel-rain", 120),
        inside, *shot("precip-tunnel-inside-rain"),
        {"cmd": "exit"},
    ]


# PQ-E / PQ-F follow-ups: cameras at the default play camera's pitch and distance (41 degrees,
# 145 m; `hex_play::play` start camera (14, 95, 125) toward (14, 0, 16)), over the town and the sea.
PLAY_TOWN = orbit(-22, 10, 240, 41, 145, "meadow", house=0.15, road=0.1, river=0.05)
PLAY_SEA = orbit(6, -2, 270, 41, 145, "ocean", ocean=0.5)
# The walker on a meadow cell south of the town, looking across its roads and houses: no empty
# cell in the frame (a level ray-cast census at eye height).
assert TILES.get((-11, 25)) == "meadow"
WALK = {"cmd": "walk_to", "x": round(to_world(-11, 25)[0], 2), "z": to_world(-11, 25)[1], "heading": 300, "pitch": -2}


def followups_script() -> list[dict]:
    """Owner PQ-E O1 (weather fog start) and PQ-F O1 (sea rings) before/after pairs: run on the
    base and the tip binaries into separate directories. The play camera is the orbit camera (not
    photo mode), since walk mode refuses to start in photo mode."""
    s: list[dict] = [
        {"cmd": "set_time_of_day", "hour": 12.0, "auto": False},
        weather(**CLEAR, cover=0.0, offset=[0, 0]),
        {"cmd": "wait", "frames": 300},
        PLAY_TOWN, *shot("fu-play-clear"),
        PLAY_SEA, *shot("fu-sea-play-dry"),
        weather(**{**CLEAR, "fog": 0.6}),
        PLAY_TOWN, *shot("fu-play-fog-0.6", 120),
        HORIZON, *shot("fu-horizon-fog-0.6"),
        weather(**{**CLEAR, "fog": 1.0}),
        PLAY_TOWN, *shot("fu-play-fog-1.0", 120),
        weather(**{**CLEAR, "storm": 1.0, "wetness": 1.0}, lightning=False),
        PLAY_TOWN, *shot("fu-play-storm", 120),
        HORIZON, *shot("fu-horizon-storm"),
        weather(**{**CLEAR, "rain": 1.0, "wetness": 1.0}),
        PLAY_TOWN, *shot("fu-play-rain-1.0", 120),
        PLAY_SEA, *shot("fu-sea-play-rain"),
        SEA, *shot("fu-sea-close-rain"),
        RIVER, *shot("fu-river-rain"),
        {"cmd": "dump_state", "name": "fu-rain-state"},
        weather(**CLEAR),
        {"cmd": "walk", "on": True, "pointer_lock": None},
        WALK, *shot("fu-walk-clear", 120),
        weather(**{**CLEAR, "fog": 0.6}),
        *shot("fu-walk-fog-0.6", 120),
        weather(**{**CLEAR, "storm": 1.0, "wetness": 1.0}, lightning=False),
        *shot("fu-walk-storm", 120),
        {"cmd": "dump_state", "name": "fu-walk-state"},
        {"cmd": "exit"},
    ]
    return s


def main() -> int:
    for name, script in (("precip-world.json", play_script()), ("precip-lightning.json", lightning_script()),
                         ("precip-tunnel.json", tunnel_script())):
        (HERE / name).write_text(json.dumps(script, indent=1) + "\n")
        print(f"wrote {name}: {len(script)} commands")
    fu = HERE.parent / "p5-precip-followups"
    fu.mkdir(exist_ok=True)
    for name, script in (("followups.json", followups_script()),):
        (fu / name).write_text(json.dumps(script, indent=1) + "\n")
        print(f"wrote {name}: {len(script)} commands")
    for name, cam in (("overview", OVERVIEW), ("horizon", HORIZON), ("river", RIVER), ("sea", SEA),
                      ("ground", GROUND), ("roofs", ROOFS)):
        print(f"{name}: {census(cam['pos'], cam['look_at'])}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
