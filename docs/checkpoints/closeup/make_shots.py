"""Writes closeup.json: every piece of the kit scenario from a standing person's eye, near enough to touch. Run from the
repo root, after `KIT_LAYOUT=/tmp/layout.json cargo test -p hex-render --features gate-tools --lib the_layout_can_be_exported`:
python3 docs/checkpoints/closeup/make_shots.py /tmp/layout.json"""
import json
import math
import pathlib
import struct
import sys

HERE = pathlib.Path(__file__).parent
SUN = 35  # degrees from +x: the side the noon light falls on, tried first


def bounds(glb):
    """LOD0's box in the piece's own frame (node translations only)."""
    raw = pathlib.Path(glb).read_bytes()
    j = json.loads(raw[20:20 + struct.unpack("<I", raw[12:16])[0]])
    lo, hi = [1e9] * 3, [-1e9] * 3
    for n in j["nodes"]:
        if "mesh" not in n or not n.get("name", "").endswith("_lod0"):
            continue
        t, s = n.get("translation", [0, 0, 0]), n.get("scale", [1, 1, 1])
        for p in j["meshes"][n["mesh"]]["primitives"]:
            a = j["accessors"][p["attributes"]["POSITION"]]
            k = 32767.0 if a.get("normalized") and a["componentType"] == 5122 else 1.0
            for i in range(3):
                lo[i] = min(lo[i], t[i] + s[i] * a["min"][i] / k)
                hi[i] = max(hi[i], t[i] + s[i] * a["max"][i] / k)
    return lo, hi


manifest = json.loads(pathlib.Path("assets/kit/manifest.json").read_text())["pieces"]
kind = {p["id"]: p["kind"] for p in manifest}
glb = {p["id"]: "assets/kit/" + p["glb"] for p in manifest}
layout = json.loads(pathlib.Path(sys.argv[1]).read_text())


def middle(p, lo, hi):
    cx, cz = (lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2
    c, s = math.cos(p["yaw"]), math.sin(p["yaw"])
    return p["x"] + c * cx + s * cz, p["z"] - s * cx + c * cz


# What can stand in the way: every tall placed piece as a circle.
solid = []
for p in layout:
    if p["piece"] in glb and kind[p["piece"]] not in ("base", "edge", "center"):
        lo, hi = bounds(glb[p["piece"]])
        if hi[1] - lo[1] > 0.9 and lo[0] < hi[0]:
            solid.append((*middle(p, lo, hi), min(hi[0] - lo[0], hi[2] - lo[2]) / 2, p))


def clear(p, x, z, px, pz):
    """The least gap between the sight line and any other tall piece."""
    best = 9.0
    for sx, sz, sr, q in solid:
        if q is p:
            continue
        t = max(0, min(1, ((sx - x) * (px - x) + (sz - z) * (pz - z)) / ((px - x) ** 2 + (pz - z) ** 2)))
        best = min(best, math.hypot(x + t * (px - x) - sx, z + t * (pz - z) - sz) - sr)
    return best


seen, shots, names, tight = set(), [], [], []
for p in layout:
    i = p["piece"]
    if i in seen or i not in glb or kind[i] in ("base", "edge", "center"):
        continue
    seen.add(i)
    lo, hi = bounds(glb[i])
    if lo[0] > hi[0]:
        print("no lod0", i)
        continue
    x, z = middle(p, lo, hi)
    r = math.hypot(hi[0] - lo[0], hi[2] - lo[2]) / 2
    tall = hi[1] - lo[1]
    d = r + (0.9 if tall < 0.8 else 2.0)
    eye = p["y"] + 1.7
    aim = p["y"] + min(max((lo[1] + hi[1]) / 2, 0.1), 1.6)
    spots = [(x + d * math.cos(math.radians(SUN + a)), z + d * math.sin(math.radians(SUN + a))) for a in (0, 30, -30, 60, -60, 90, -90, 135, -135, 180)]
    gap, px, pz = max(((min(clear(p, x, z, *q), 0.5), *q) for q in spots), key=lambda g: g[0])
    if gap <= 0:
        tight.append(i)
    shots += [{"cmd": "camera", "pos": [round(px, 3), round(eye, 3), round(pz, 3)], "look_at": [round(x, 3), round(aim, 3), round(z, 3)]},
              {"cmd": "wait", "frames": 24}, {"cmd": "screenshot", "name": f"cu-{i}"}, {"cmd": "wait", "frames": 2}]
    names.append(i)
out = [{"cmd": "wait", "frames": 300}, *shots, {"cmd": "exit"}]
(HERE / "closeup.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
print("no clear side:", *tight)
print(len(names), "pieces; not in the kit scenario:", " ".join(sorted(set(k for k, v in kind.items() if v not in ("base", "edge", "center")) - seen)))
