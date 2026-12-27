"""The six townspeople together: a row, faces from 1.5 m, the walk from the side and front, the LODs, and the
hem as it is and as proposed (handback/hem-proposal.wesl).

  blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/townsfolk/six.py -- <stage dir> <out dir>"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "handback"))
import pose_check as pc

stage, out = (pathlib.Path(p) for p in sys.argv[sys.argv.index("--") + 1:][:2])
IDS = list(pc.GAIT)
RIG = {p: json.loads((stage / p / "bake-report.json").read_text())["person"] for p in IDS}
LOD = {p: [pc.read_lod(stage / p / f"{p}.glb", f"{p}_lod{i}") for i in range(3)] for p in IDS}


def put(p, x, z=0.0, yaw=0.0, phase=None, lod=0, y=0.0):
    pc.CYCLE, pc.SWING = pc.GAIT[p]
    o = pc.add(LOD[p][lod], pc.material(p, stage / p, *pc.LOOK[p]), (x, y), yaw, phase, RIG[p])
    o.location.z = z


s, cam = pc.stage((2400, 1000))
for i, p in enumerate(IDS):
    put(p, (i - 2.5) * 0.78)
pc.shoot(s, cam, (0, -9, 0.90), (0, 0, 0.90), out / "six-row.jpg", ortho=2.0)
# The game's 45 degree view at 1080p, 1.5 m from the eye to the face, cropped to each head by sheet_six.sh.
for i, p in enumerate(IDS):
    for v, yaw in (("front", 0), ("34", -40)):
        s, cam = pc.stage((1920, 1080))
        put(p, 0, yaw=yaw)
        z = RIG[p]["height"] - 0.17
        pc.shoot(s, cam, (0, -1.5, z), (0, 0, z - 0.04), out / f"face-{i}-{v}.tmp.jpg", fov=45)
for view, yaw in (("side", -90), ("front", 0)):
    for i, p in enumerate(IDS):
        s, cam = pc.stage((2400, 620))
        for k in range(8):
            put(p, (k - 3.5) * 0.93, yaw=yaw, phase=k / 8)
        pc.shoot(s, cam, (0, -9, 0.92), (0, 0, 0.90), out / f"walk-{view}-{i}.tmp.jpg", ortho=1.95)
s, cam = pc.stage((2400, 1900))
for i, p in enumerate(IDS):
    for k in range(3):
        put(p, (i % 3 - 1) * 2.55 + (k - 1) * 0.80, yaw=-30, lod=k, z=0.0, y=0.0) if i < 3 else None
pc.shoot(s, cam, (0, -9, 0.90), (0, 0, 0.90), out / "lods-0.tmp.jpg", ortho=6.2)
s, cam = pc.stage((2400, 1900))
for i, p in enumerate(IDS[3:]):
    for k in range(3):
        put(p, (i - 1) * 2.55 + (k - 1) * 0.80, yaw=-30, lod=k)
pc.shoot(s, cam, (0, -9, 0.90), (0, 0, 0.90), out / "lods-1.tmp.jpg", ortho=6.2)
for h in (False, True):
    pc.HEM_KNEE = h
    s, cam = pc.stage((2400, 620))
    for i, (p, ph) in enumerate((p, ph) for p in ("person_overcoat", "person_cardigan") for ph in (0, 0.125, 0.25, 0.375)):
        put(p, (i - 3.5) * 0.93, yaw=-90, phase=ph)
    pc.shoot(s, cam, (0, -9, 0.92), (0, 0, 0.90), out / f"hem-{int(h)}.tmp.jpg", ortho=1.95)
