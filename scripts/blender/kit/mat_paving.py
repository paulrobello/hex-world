"""Tileable 'paving' PBR set: the irregular grey-buff stone flags of the town pavements (P6,
assets-source/refs/town_street ref-1 and ref-3), 1024² over TILE_M = 2 * APOTHEM / 7 = 3.959 m
(258.7 px/m), mapped on UV0 through `tileUvScale` (`_town_street.py`), never in world space: world
mapping does not turn with the tile, so joints would leave the street's direction at four of the six
rotations.

U runs along the street, V across it. V holds three bands (m, from v = 0):
  [0, FLAG_W]                 flags, strip A
  [FLAG_W, 2 FLAG_W]          flags, strip B
  [2 FLAG_W, TILE_M]          the outer stone edging, EDGING_W wide
The flags lie in ranks across the pavement, as in the references: each rank runs from the kerb to the
edging with an unbroken joint on both sides, and is cut into flags of its own lengths. A joint crosses the
whole strip between any two ranks, so `_town_street.py` can lay the ranks in any order and either way
round without a step.

Drawn in numpy as `mat_brick.py`: noise is band-limited in the FFT domain, so it is periodic. Arrays are
in Blender pixel order (row 0 = v 0); the normal is OpenGL tangent space (+Y = +v). AO = 1."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lib import bake, export, scene

from _town_paving import TILE_M, edging_stones, flag_stones

SET, SIZE = "paving", 1024
PX_M = SIZE / TILE_M
JOINT_M = 0.013
GENERATOR = pathlib.Path(__file__).resolve()
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
scene.reset_scene(f"mat_{SET}")
rng = np.random.default_rng(int.from_bytes(SET.encode(), "big"))

def srgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255


def pnoise(lo: float, hi: float, stretch: float = 1.0, fall: float = 1.0) -> np.ndarray:
    """Periodic noise, mean 0.5, std about 0.18, from lo to hi cycles per tile with amplitude falling as
    frequency ** -fall (several scales at once: one band alone reads as camouflage blotches); `stretch` > 1
    draws it out along u."""
    f = np.fft.fftfreq(SIZE) * SIZE
    fx, fy = np.meshgrid(f, f)
    r = np.hypot(fx * stretch, fy)
    spec = np.fft.fft2(rng.standard_normal((SIZE, SIZE)))
    spec *= np.where((r >= lo) & (r <= hi), np.maximum(r, 1.0) ** -(1.0 + fall) * lo, 0.0)
    n = np.real(np.fft.ifft2(spec))
    n = (n - n.mean()) / (n.std() + 1e-9)
    return np.clip(0.5 + 0.18 * n, 0.0, 1.0).astype(np.float32)


stones = flag_stones() + edging_stones()  # (u0, u1, v0, v1, is edging) in metres

c = (np.arange(SIZE, dtype=np.float32) + 0.5) / PX_M
U, V = np.meshgrid(c, c)
ids = np.full((SIZE, SIZE), -1)
edge = np.zeros((SIZE, SIZE), np.float32)
lu, lv = np.zeros_like(edge), np.zeros_like(edge)
for i, (u0, u1, v0, v1, outer) in enumerate(stones):
    m = (U >= u0) & (U < u1) & (V >= v0) & (V < v1)
    ids[m] = i
    # Worn corners: the distance to the joint is rounded where two sides meet.
    # The edging has no joint on its outer side: there its top turns down into its face.
    du, dv = np.minimum(U - u0, u1 - U)[m], (V - v0 if outer else np.minimum(V - v0, v1 - V))[m]
    r = 0.028
    qu, qv = np.maximum(r - du, 0), np.maximum(r - dv, 0)
    edge[m] = np.where((du < r) & (dv < r), r - np.hypot(qu, qv), np.minimum(du, dv))
    lu[m], lv[m] = (U[m] - u0) / (u1 - u0) - 0.5, (V[m] - v0) / (v1 - v0) - 0.5
assert (ids >= 0).all()

n = len(stones)
is_edging = np.array([s[4] for s in stones])
wob = (pnoise(10, 160, fall=0.3) - 0.5) * 0.013  # a ragged arris
gap = edge - JOINT_M / 2 + wob
stone = gap > 0

# Tones: mostly mid grey, some buff, some blue-grey, each a little lighter or darker (ref-3).
TONES = [srgb(h) for h in ("#8f8b83", "#9c9689", "#847f76", "#8d8c89", "#a19a8a", "#7e7c78", "#948f85", "#8a8983")]
tone = np.stack([TONES[i] for i in rng.integers(len(TONES), size=n)]) * rng.uniform(0.86, 1.08, (n, 1))
tone[is_edging] = np.stack([srgb("#b0a693")] * int(is_edging.sum())) * rng.uniform(0.94, 1.05, (int(is_edging.sum()), 1))
rgb = tone[ids].astype(np.float32)

# Riven stone: soft beds along u on some flags and across on others, with pale scuffs on the ridges.
along, across = pnoise(9, 420, 5.0, 0.2), pnoise(9, 420, 5.0, 0.2).T
turned = (rng.random(n) < 0.45)[ids]
bed = np.where(turned, across, along)
mottle, grain, broad = pnoise(9, 480, fall=0.55), pnoise(120, 500, fall=0.0), pnoise(4, 24)
rgb *= (0.84 + 0.32 * mottle)[..., None] * (0.92 + 0.16 * grain)[..., None] * (0.93 + 0.14 * broad)[..., None]
scuff = np.clip((bed - 0.62) / 0.16, 0, 1) * np.clip((broad - 0.38) / 0.25, 0, 1)
rgb = rgb + (srgb("#bab6ac") - rgb) * (0.42 * scuff)[..., None]
# Hollows between the beds hold dirt.
rgb *= (1 - 0.20 * np.clip((0.36 - bed) / 0.2, 0, 1))[..., None]
stain = np.clip((broad - 0.6) / 0.25, 0, 1) * np.clip((mottle - 0.45) / 0.3, 0, 1)
rgb = rgb + (srgb("#6d6250") - rgb) * (0.22 * stain)[..., None]
# Grime gathers in the last centimetres beside a joint.
rgb *= (0.78 + 0.22 * np.clip(gap / 0.016, 0, 1))[..., None]
# The arris is worn pale, more on some stretches than others.
worn = np.exp(-(((gap - 0.020) / 0.009) ** 2)) * np.clip((mottle - 0.38) / 0.25, 0, 1)
rgb = rgb + (srgb("#b9b4a8") - rgb) * (0.40 * worn)[..., None]

joint = srgb("#3a352d") * (0.8 + 0.4 * grain)[..., None]
blend = np.clip(gap / 0.004 + 0.5, 0, 1)[..., None]
rgb = np.clip(joint + (rgb - joint) * blend, 0, 1).astype(np.float32)

# Height (m): joints 6 mm down, a rounded arris, up to about 2 mm of riven relief; a slight tilt per
# stone catches the light differently on each. Shading only: the mesh is flat.
tilt = rng.uniform(-1, 1, (n, 2)) * 0.0022
height = 0.006 * np.sqrt(np.clip(gap / 0.012, 0, 1)) + np.where(
    stone, 0.0034 * (bed - 0.5) + 0.0009 * (grain - 0.5) + tilt[ids, 0] * lu + tilt[ids, 1] * lv, 0)
rough = np.where(stone, 0.80 + 0.12 * mottle - 0.05 * scuff, 0.95).astype(np.float32)

d = 1.0 / PX_M
gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * d)
gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * d)
nrm = np.stack([-gx, -gy, np.ones_like(gx)], -1)
nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)

out.mkdir(parents=True, exist_ok=True)
ones = np.ones((SIZE, SIZE), np.float32)
bake.write_png(SIZE, np.concatenate([rgb, ones[..., None]], -1).reshape(-1, 4), out / f"{SET}.albedo.png",
               non_color=False)
bake.write_png(SIZE, np.concatenate([nrm * 0.5 + 0.5, ones[..., None]], -1).reshape(-1, 4).astype(np.float32),
               out / f"{SET}.normal.png")
bake.write_png(SIZE, np.stack([ones, rough, 0 * ones, ones], -1).reshape(-1, 4), out / f"{SET}.orm.png")

lum = rgb.mean(-1)
z = (lum - lum.mean()) / (lum.std() + 1e-9)
lin = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
stats = {"albedoMeanSrgb": [round(float(x), 4) for x in rgb.reshape(-1, 3).mean(0)],
         "albedoMeanLinear": [round(float(x), 4) for x in lin.reshape(-1, 3).mean(0)],
         "stoneCover": round(float(stone.mean()), 4), "stones": n, "roughMean": round(float(rough.mean()), 4),
         "mirrorCorrelation": {"flipU": round(float((z * z[:, ::-1]).mean()), 4),
                               "flipV": round(float((z * z[::-1, :]).mean()), 4)}}
print(f"{SET}: {stats}")
bake.write_bake_report(str(out / "bake-report.json"),
                       generator=GENERATOR.relative_to(export.REPO).as_posix(),
                       generatorSha256=bake.sha256_file(GENERATOR),
                       set=SET, size=SIZE, tileM=TILE_M, device="numpy", samples=0, method="numpy-drawn",
                       stats=stats)
