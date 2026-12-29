"""Writes water.json: `ship_drifter` on ocean tile (2, 1) of the `water_kit` look-dev water, from the wheel's eye
(ahead, 30 degrees down, port, starboard), close by, at the reference's angle and with each LOD forced.
Run from the repo root, then `make shots-piece SCRIPT=docs/checkpoints/ship_drifter/water.json OUT=docs/checkpoints/ship_drifter`."""
import json
import math
import pathlib

R, Q, ROW, YAW = 16.0, 2, 1, 150.0  # the BOATS row of kit_scene.rs
CX, CZ = R * math.sqrt(3) * (Q + ROW / 2), R * 1.5 * ROW
C, S = math.cos(math.radians(-YAW)), math.sin(math.radians(-YAW))  # kit_scene turns a piece by -yaw about +Y


def world(x, y, z):
    """Ship frame (runtime: x to the bow, y up, z to starboard) to world."""
    return [round(CX + C * x + S * z, 3), round(y, 3), round(CZ - S * x + C * z, 3)]


EYE = (-0.85, 2.95, 0.0)
far = lambda d: tuple(EYE[i] + 10 * d[i] for i in range(3))
# (camera, look at, forced LOD). The kit scenario keeps the default 45 degree view; walk mode's 60 degrees at the
# wheel is in the Blender pictures (views.py), because photo mode, which sets the angle, runs only in play.
SHOTS = {
    "ship-wheel-ahead": (EYE, far((1, -0.07, 0)), "auto"),
    "ship-wheel-down": (EYE, far((0.866, -0.5, 0)), "auto"),
    "ship-wheel-port": (EYE, far((0, -0.12, -1)), "auto"),
    "ship-wheel-starboard": (EYE, far((0, -0.12, 1)), "auto"),
    "ship-wheel-lamp": (EYE, far((-0.62, 0.12, -0.62)), "auto"),
    "ship-ref": ((14.4, 7.0, -9.2), (0.4, 3.0, 0.0), "auto"),
    "ship-stern": ((-13.4, 5.0, 9.4), (-0.4, 3.0, 0.0), "auto"),
    "ship-deck": ((-0.2, 3.6, -3.6), (3.6, 1.0, 0.4), "auto"),
    "ship-house": ((3.2, 3.6, -4.6), (-1.2, 2.3, 0.0), "auto"),
    "ship-play": ((38.0, 40.0, -38.0), (0.0, 1.0, 0.0), "auto"),
    "ship-lod1": ((14.4, 7.0, -9.2), (0.4, 3.0, 0.0), "1"),
    "ship-lod2": ((14.4, 7.0, -9.2), (0.4, 3.0, 0.0), "2"),
}
out = [{"cmd": "scenario", "name": "water_kit"}, {"cmd": "wait", "frames": 240}]
for name, (pos, at, lod) in SHOTS.items():
    out += [{"cmd": "debug", "force_lod": lod}, {"cmd": "camera", "pos": world(*pos), "look_at": world(*at)},
            {"cmd": "wait", "frames": 40}, {"cmd": "screenshot", "name": name}, {"cmd": "wait", "frames": 3}]
out += [{"cmd": "dump_state", "name": "ship-state"}, {"cmd": "wait", "frames": 10}, {"cmd": "exit"}]
(pathlib.Path(__file__).parent / "water.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
