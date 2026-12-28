"""Shimmer check: a slow sideways camera pan, a third of a pixel a frame, over the beacon and the street lamp.
  pan.py write <script.json>    the capture script (after make_shots.py; same world)
  pan.py measure <shots dir>    how much each post's summed contrast with the pavement changes from frame to frame
  pan.py sheet <shots dir> <out.png>   the frames, enlarged"""
import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
X, Z = 13.856, 24.0
POSTS = {"beacon": (X + 2.65, Z - 3.62, 0.3, 2.1), "lamp": (X + 6.4, Z - 3.62, 0.3, 2.1)}  # x, z, foot and top used
STEPS = {160: 0.04, 410: 0.10}
FRAMES = 12


def pose(d, i):
    a, e = math.radians(12), math.radians(30)
    x, z, _, _ = POSTS["beacon"]
    dz = STEPS[d] * i
    return ([x + d * math.cos(e) * math.cos(a), 1.5 + d * math.sin(e), z + d * math.cos(e) * math.sin(a) + dz],
            [x, 1.5, z + dz])


def write(path):
    base = json.loads((HERE / "town-beacon.json").read_text())
    out = base[:next(i for i, c in enumerate(base) if c.get("name") == "town-beacon-state")]
    for d in STEPS:
        for i in range(FRAMES):
            pos, look = pose(d, i)
            out += [{"cmd": "camera", "pos": pos, "look_at": look}, {"cmd": "wait", "frames": 30 if i == 0 else 1},
                    {"cmd": "screenshot", "name": f"pan-{d}-{i:02d}"}]
    pathlib.Path(path).write_text(json.dumps(out + [{"cmd": "exit"}]))


def project(d, i, p):
    """Pixel (x, y) of the world point `p` in a 1600 x 1000 frame with a 45 degree vertical field of view."""
    import numpy as np
    eye, look = (np.array(v, float) for v in pose(d, i))
    f = (look - eye) / np.linalg.norm(look - eye)
    r = np.cross(f, (0, 1, 0))
    r /= np.linalg.norm(r)
    v = np.array(p) - eye
    k = 500 / math.tan(math.radians(22.5)) / (v @ f)
    return 800 + k * (v @ r), 500 - k * (v @ np.cross(r, f))


def measure(shots):
    """Mean brightness of a strip that follows each post (3 px wide, sampled between pixels), its spread over the pan
    and its change from frame to frame. `bare` is the same strip on empty pavement at the same distance from the
    kerb, between the two posts: what the paving and the image noise do alone."""
    import numpy as np
    from PIL import Image
    spots = dict(POSTS, bare=((POSTS["beacon"][0] + POSTS["lamp"][0]) / 2, Z - 3.62, 0.3, 2.1))
    for d in STEPS:
        for name, (x, z, lo, hi) in spots.items():
            means = []
            for i in range(FRAMES):
                g = np.asarray(Image.open(f"{shots}/pan-{d}-{i:02d}.jpg").convert("L")).astype(float)
                (x1, y1), (x0, y0) = project(d, i, (x, hi, z)), project(d, i, (x, lo, z))
                t = np.linspace(0, 1, 40)[:, None]
                px = x0 + (x1 - x0) * t + np.linspace(-1, 1, 9)[None] - 0.5
                py = y0 + (y1 - y0) * t + np.zeros((1, 9)) - 0.5
                j, k = np.floor(px).astype(int), np.floor(py).astype(int)
                fx, fy = px - j, py - k
                v = ((g[k, j] * (1 - fx) + g[k, j + 1] * fx) * (1 - fy)
                     + (g[k + 1, j] * (1 - fx) + g[k + 1, j + 1] * fx) * fy)
                means.append(v.mean())
            m = np.array(means)
            print(f"{d} m {name:6s} mean {m.mean():6.1f}  range {np.ptp(m):4.1f}  frame to frame "
                  f"{np.abs(np.diff(m)).mean():4.1f} (of 255)")


def sheet(shots, out):
    from PIL import Image
    im = Image.new("RGB", (FRAMES * 160, 2 * 200))
    for r, d in enumerate(STEPS):
        for i in range(FRAMES):
            f = Image.open(f"{shots}/pan-{d}-{i:02d}.jpg").convert("RGB").crop((788, 485, 812, 515))
            im.paste(f.resize((160, 200), Image.NEAREST), (i * 160, r * 200))
    im.save(out)


{"write": write, "measure": measure, "sheet": sheet}[sys.argv[1]](*sys.argv[2:])
