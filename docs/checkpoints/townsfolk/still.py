"""Stills of a person piece for the owner: rest views, the face as a player sees it from 1.5 m, colours.

  blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/townsfolk/still.py -- <piece> <dir> <out dir>"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "handback"))
import pose_check as pc

piece, d, out = sys.argv[sys.argv.index("--") + 1:][:3]
only = sys.argv[sys.argv.index("--") + 4:]
d, out = pathlib.Path(d), pathlib.Path(out)
m = pc.read_lod(d / f"{piece}.glb", f"{piece}_lod0")
want = lambda n: not only or n in only  # noqa: E731
for name, yaw in (("front", 0), ("side", -90), ("back", 180), ("three-quarter", -35)):
    if want(name):
        s, cam = pc.stage((900, 1400))
        pc.add(m, pc.material(piece, d, 0, 0), (0, 0), yaw)
        pc.shoot(s, cam, (0, -9, 0.95), (0, 0, 0.88), out / f"rest-{name}.jpg", ortho=1.95)
# 1920 x 1080 at the game's 45 degree vertical view, 1.5 m away at eye height.
for name, yaw in (("face", 0), ("face-34", -40), ("face-side", -90)):
    if want(name):
        s, cam = pc.stage((1920, 1080))
        pc.add(m, pc.material(piece, d, 0, 0), (0, 0), yaw)
        pc.shoot(s, cam, (0, -1.5, 1.62), (0, 0, 1.45), out / f"{name}-1p5m.jpg", fov=45)
for name, yaw, at, fov in (("zoom-face", 0, (0, 0, 1.61), 11), ("zoom-34", -40, (0, 0, 1.61), 11), ("zoom-side", -90, (0, 0, 1.61), 11),
                           ("zoom-hand", 90, (0, 0, 0.85), 12), ("zoom-chest", 0, (0, 0, 1.25), 22), ("zoom-feet", -35, (0.05, 0, 0.12), 18),
                           ("zoom-hands-front", 0, (0.24, 0, 0.82), 11)):
    if name in only:
        s, cam = pc.stage((1000, 1000))
        pc.add(m, pc.material(piece, d, 0, 0), (0, 0), yaw)
        pc.shoot(s, cam, (at[0], -1.7, at[2] + 0.02), at, out / f"{name}.jpg", fov=fov)
if want("colours"):
    s, cam = pc.stage((1600, 1200))
    for i in range(3):
        pc.add(m, pc.material(piece, d, i, i), ((i - 1) * 0.78, 0), -20)
    pc.shoot(s, cam, (0, -9, 1.0), (0, 0, 0.90), out / "colours.jpg", ortho=2.0)
if "lods" in only:
    s, cam = pc.stage((1600, 1200))
    for i in range(3):
        pc.add(pc.read_lod(d / f"{piece}.glb", f"{piece}_lod{i}"), pc.material(piece, d, 0, 0), ((i - 1) * 0.78, 0), -30)
    pc.shoot(s, cam, (0, -9, 1.0), (0, 0, 0.90), out / "lods.jpg", ortho=2.0)
