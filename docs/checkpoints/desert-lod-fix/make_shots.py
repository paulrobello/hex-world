"""Writes shots.json: the desert checkpoint's world (docs/checkpoints/desert/desert.json up to its first long
wait), then the same cameras with LOD2 and with LOD1 forced, then two real distances at the automatic LOD.
LOD2, whose mesh did not change, comes first: shot after LOD1 it differed by a few more pixels.
From the repo root: python3 docs/checkpoints/desert-lod-fix/make_shots.py"""

import json
import pathlib

HERE = pathlib.Path(__file__).parent
src = json.loads((HERE.parent / "desert/desert.json").read_text())
built = next(i for i, c in enumerate(src) if c.get("frames") == 420) + 1


def camera_of(name):
    at = next(i for i, c in enumerate(src) if c.get("name") == name)
    return next(c for c in reversed(src[:at]) if c["cmd"] == "camera")


# Tile (4, 0) is unturned and (4, 1) is desert, so its edge 1, where the old LOD1 rose, is a real seam near
# (116, 8.6); the desert checkpoint's seam cameras look at (4, 0)'s edge 0 beside it.
CAMERAS = {
    "defect-close": {"cmd": "camera", "pos": [111.5, 5.5, 1.5], "look_at": [116.1, 0, 8.6]},
    "seam-close": camera_of("desert-seam-close"),
    "seam-low": camera_of("desert-seam-low"),
    "group": camera_of("desert-group"),
    "group-top": camera_of("desert-group-top"),
}
FAR = {  # the bands switch at 150 m and 400 m; every desert tile is past 450 m from the second camera
    "far-200m": {"cmd": "camera", "pos": [126.0, 130, 160.0], "look_at": [118.0, 0, 10.0]},
    "far-450m": {"cmd": "camera", "pos": [136.0, 340, 420.0], "look_at": [118.0, 0, 10.0]},
}
out = src[:built]
for lod in ("2", "1"):
    out.append({"cmd": "debug", "force_lod": lod})
    for name, cam in CAMERAS.items():
        out += [cam, {"cmd": "wait", "frames": 90}, {"cmd": "screenshot", "name": f"{name}-lod{lod}"}]
out.append({"cmd": "debug", "force_lod": "auto"})
for name, cam in FAR.items():
    out += [cam, {"cmd": "wait", "frames": 90}, {"cmd": "screenshot", "name": name}]
out += [{"cmd": "wait", "frames": 30}, {"cmd": "exit"}]
(HERE / "shots.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
