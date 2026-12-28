"""Writes seats.json: eye-level views from candidate seats in the still rowing and sailing boats of
`docs/checkpoints/boats-play/boats.hexworld`, at noon and dusk, to choose each boat's seat. Run from the repo root."""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).parent
WATER = -1.4
# World XZ, heading XZ of the two boats that lie still (`play.boats`).
ROW = ((41.569, 25.465), (-1.0, 0.0))
SAIL = ((157.184, 26.75), (0.5, -0.866))
# Eye in the boat's frame: forward of its middle, to starboard, over the water at rest (m).
SEATS = {
    "row-mid": (ROW, (0.15, 0.0, 1.00)),
    "row-stern": (ROW, (-0.95, 0.0, 1.05)),
    "row-stern-high": (ROW, (-1.15, 0.0, 1.35)),
    "sail-stern": (SAIL, (-1.95, 0.0, 1.20)),
    "sail-port": (SAIL, (-1.75, -0.55, 1.25)),
    "sail-stbd": (SAIL, (-1.75, 0.55, 1.25)),
    "sail-stern-high": (SAIL, (-2.15, 0.0, 1.75)),
}
LOOKS = {"ahead": (0.0, -6.0), "down": (0.0, -38.0), "side": (90.0, -20.0)}


def camera(boat, eye, look):
    (x, z), (hx, hz) = boat
    fwd, stbd, up = eye
    rx, rz = -hz, hx
    p = [x + hx * fwd + rx * stbd, WATER + up, z + hz * fwd + rz * stbd]
    a, pitch = math.radians(look[0]), math.radians(look[1])
    dx, dz = hx * math.cos(a) + rx * math.sin(a), hz * math.cos(a) + rz * math.sin(a)
    q = [p[0] + 10 * dx * math.cos(pitch), p[1] + 10 * math.sin(pitch), p[2] + 10 * dz * math.cos(pitch)]
    return {"cmd": "camera", "pos": [round(v, 3) for v in p], "look_at": [round(v, 3) for v in q]}


out = [{"cmd": "load", "path": "docs/checkpoints/boats-play/boats.hexworld"}, {"cmd": "wait", "frames": 30},
       {"cmd": "hover", "q": 30, "r": -30}, {"cmd": "toggle", "what": "photo"},
       {"cmd": "photo", "dof": "off", "fov": 65, "pause_agents": False}, {"cmd": "wait", "frames": 240}]
for hour, name in ((12.0, "noon"), (18.3, "dusk")):
    out += [{"cmd": "set_time_of_day", "hour": hour, "auto": False}, {"cmd": "wait", "frames": 60}]
    for seat, (boat, eye) in SEATS.items():
        for look, angles in LOOKS.items():
            if name == "dusk" and look != "ahead":
                continue
            out += [camera(boat, eye, angles), {"cmd": "wait", "frames": 60},
                    {"cmd": "screenshot", "name": f"seat-{seat}-{look}-{name}"}, {"cmd": "wait", "frames": 3}]
out += [{"cmd": "dump_state", "name": "seat-state"}, {"cmd": "exit"}]
(HERE / "seats.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
