"""Tileable 'peat' PBR set (1024² over 4 m = 256 px/m, as moss): the swamp's wet near-black peat, and in the
two ORM channels a tileable set leaves unused, the moss that `kit_common.wesl` `bog` grows over it
(refs swamp/ref-1). One set carries both, because a second one would take the kit pipeline past WebGPU's
16 sampled textures per stage.

- albedo, normal, ORM.G: the peat, clods and smears with a damp sheen where it lies low.
- ORM.R: the moss's clumps, a hand to a metre across, which make its edge ragged.
- ORM.B: the moss's tufts and sprigs, which shade it. (`bog` writes metallic 0 itself.)

Drawn in numpy like `mat_moss.py`: white noise filtered in the FFT domain, so the tile is periodic on both
axes by construction. Arrays are in Blender pixel order (row 0 = v 0); the normal is OpenGL tangent space
(+Y = +v)."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from lib import bake, export, scene

SET, SIZE, TILE_M = "peat", 1024, 4.0
PX_M = SIZE / TILE_M
GENERATOR = pathlib.Path(__file__).resolve()
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
scene.reset_scene(f"mat_{SET}")
rng = np.random.default_rng(int.from_bytes(SET.encode(), "big"))

f = np.fft.fftfreq(SIZE) * SIZE
FX, FY = np.meshgrid(f, f)
FR = np.hypot(FX, FY)


def srgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float64) / 255


def to_linear(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055)


def cloud(lo: float, hi: float, power: float = 1.0, stretch: tuple[float, float] = (1.0, 1.0)) -> np.ndarray:
    """Unit-variance noise from `lo` to `hi` cycles per tile, falling off as 1 / frequency^power; `stretch`
    scales its two frequency axes, so (1, 3) draws smears along u."""
    r = np.maximum(np.hypot(FX * stretch[0], FY * stretch[1]), 1e-6)
    gain = r ** -power / (1.0 + (lo / r) ** 6) / (1.0 + (r / hi) ** 6)
    n = np.real(np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIZE, SIZE))) * gain))
    return (n - n.mean()) / (n.std() + 1e-12)


def step(a: float, b: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def mix(a: np.ndarray, b: np.ndarray, t: np.ndarray) -> np.ndarray:
    return a + (b - a) * t[..., None]


# The peat: clods with ridges between them, smears where it was wet, crumbs and a few pale root fibres.
clod, smear, crumb, swell = cloud(7, 60, 1.0), cloud(6, 90, 0.9, (1.0, 2.6)), cloud(70, 420, 0.5), cloud(2, 8)
ridge = 1.0 - np.abs(np.tanh(0.9 * cloud(9, 46, 0.9)))
body = 0.5 + 0.5 * np.tanh(0.55 * clod + 0.45 * smear + 0.18 * crumb)
fibre = step(1.9, 2.7, cloud(40, 260, 0.4, (1.0, 5.0)) + 0.3 * crumb)
wet = step(0.60, 0.18, body + 0.05 * swell)  # the low ground between the clods holds the damp

deep, dark, dry, root = (to_linear(srgb(h)) for h in ("#1d1917", "#312a25", "#484039", "#6b5c4c"))
rgb = mix(mix(deep, dark, step(0.05, 0.6, body)), dry, step(0.55, 1.0, body) * 0.8)
rgb = mix(rgb, np.broadcast_to(root, rgb.shape), 0.55 * fibre)
rgb = np.clip(rgb * (1.0 + 0.07 * np.clip(crumb, -2.5, 2.5) + 0.05 * np.clip(swell, -2, 2))[..., None], 0, 1)
rough = np.clip(0.56 + 0.10 * body + 0.03 * crumb - 0.32 * wet, 0.24, 0.85)

# The moss, packed in ORM.R and ORM.B.
clump = 0.5 + 0.5 * np.tanh(0.8 * cloud(4, 50, 1.15))
tuft = 0.5 + 0.5 * np.tanh(0.60 * cloud(24, 150, 0.8) + 0.45 * cloud(110, 420, 0.5))

height = 0.026 * body + 0.010 * ridge + 0.0025 * crumb + 0.004 * tuft
d = 1.0 / PX_M
gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * d)
gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * d)
slope = np.hypot(gx, gy)
soft = 0.5 * np.tanh(slope / 0.5) / np.maximum(slope, 1e-9)  # no slope past 27 degrees
n = np.stack([-gx * soft, -gy * soft, np.ones_like(gx)], -1)
n /= np.linalg.norm(n, axis=-1, keepdims=True)

out.mkdir(parents=True, exist_ok=True)
ones = np.ones((SIZE, SIZE))


def write(channel: str, planes: list, non_color: bool = True) -> None:
    px = np.stack(planes, -1).reshape(-1, 4).astype(np.float32)
    bake.write_png(SIZE, px, out / f"{SET}.{channel}.png", non_color=non_color)


enc = to_srgb(rgb)
write("albedo", [enc[..., 0], enc[..., 1], enc[..., 2], ones], non_color=False)
write("normal", [n[..., 0] * 0.5 + 0.5, n[..., 1] * 0.5 + 0.5, n[..., 2] * 0.5 + 0.5, ones])
write("orm", [clump, rough, tuft, ones])

lum = rgb.mean(-1)
zl = (lum - lum.mean()) / lum.std()
stats = {"albedoMeanLinear": [round(float(x), 4) for x in rgb.reshape(-1, 3).mean(0)],
         "lumStdOverMean": round(float(lum.std() / lum.mean()), 4), "roughMean": round(float(rough.mean()), 4),
         "roughP05": round(float(np.percentile(rough, 5)), 4), "slopeP95": round(float(np.percentile(slope * soft, 95)), 4),
         "clumpMean": round(float(clump.mean()), 4), "tuftMean": round(float(tuft.mean()), 4),
         "mirrorCorrelation": {"flipU": round(float((zl * zl[:, ::-1]).mean()), 4),
                               "flipV": round(float((zl * zl[::-1, :]).mean()), 4)}}
print(f"{SET}: {stats}")
bake.write_bake_report(str(out / "bake-report.json"),
                       generator=GENERATOR.relative_to(export.REPO).as_posix(),
                       generatorSha256=bake.sha256_file(GENERATOR),
                       set=SET, size=SIZE, tileM=TILE_M, device="numpy", samples=0, method="numpy-drawn",
                       packed={"orm.r": "moss clumps", "orm.b": "moss tufts"}, stats=stats)
