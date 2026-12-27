"""A person beside an existing kit piece, both with their maps under one light.

  blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/townsfolk/beside.py -- <piece> <dir> <other> <dir> <out.jpg>"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "handback"))
import pose_check as pc

piece, d, other, od, out = sys.argv[sys.argv.index("--") + 1:][:5]
s, cam = pc.stage((1600, 1000))
for pid, folder, x, yaw in ((piece, d, -0.95, -30), (other, od, 0.55, -50)):
    folder = pathlib.Path(folder)
    pc.add(pc.read_lod(folder / f"{pid}.glb", f"{pid}_lod0"), pc.material(pid, folder, 0, 0), (x, 0), yaw)
pc.shoot(s, cam, (0, -9, 1.3), (0, 0, 0.88), out, ortho=3.3)
