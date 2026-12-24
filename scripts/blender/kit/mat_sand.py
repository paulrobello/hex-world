"""Tileable 'sand' PBR set (1024² over 4 m = 256 px/m, as soil): the desert's fine, dry, pale golden
sand combed into soft wind ripples (refs desert/ref-1, ref-2).

Drawn in numpy like `mat_litter.py`: every field is white noise filtered in the FFT domain, so the
tile is periodic on both axes by construction. The ripples are one narrow lobe of that spectrum: its
inverse transform is complex, and its phase is a wave train with the forks and dying crests real wind
ripples have, instead of a warped sine whose every crest runs right across the tile. 4 m rather than
2 m so about 13 crests pass before the pattern repeats; the pieces' COLOR_0 (`_desert_ground.py`) varies the
tone and the detail weight on top, so the repeat does not read from the play camera.

Arrays are in Blender pixel order (row 0 = v 0); the normal is OpenGL tangent space (+Y = +v). AO = 1
like every tileable set. The albedo's mean is part of the contract with `_desert_ground.py` (SAND_MEAN)."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from lib import bake, export, scene

SET, SIZE, TILE_M = "sand", 1024, 4.0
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


def field(gain: np.ndarray) -> np.ndarray:
    """White noise shaped by `gain` in the frequency domain (complex when the gain is one-sided)."""
    return np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIZE, SIZE))) * gain)


def band(lo: float, hi: float) -> np.ndarray:
    """Unit-variance noise between about lo and hi cycles per tile."""
    n = np.real(field(np.exp(-0.5 * ((FR - (lo + hi) / 2) / max((hi - lo) / 2, 1e-6)) ** 2)))
    return (n - n.mean()) / (n.std() + 1e-12)


# Ripples: 13 crests across v and 3 across u (about 0.30 m apart, their crests a few degrees off the
# u axis), with enough spread for forks. `amp` lets a patch of ripples die away into smooth sand.
KX, KY = 3.0, 13.0
lobe = np.exp(-0.5 * (((FX - KX) / 1.9) ** 2 + ((FY - KY) / 1.7) ** 2))
z = field(lobe)
amp = np.abs(z)
amp = np.clip(amp / np.percentile(amp, 35), 0.0, 1.0)
amp = 0.25 + 0.75 * amp * amp * (3 - 2 * amp)
phase = np.angle(z)
# A rounded crest with a longer windward side: the second harmonic leans the wave.
wave = 0.5 + 0.5 * (np.cos(phase) + 0.22 * np.cos(2 * phase - 1.1)) / 1.22
soft = band(5, 14)
grain = band(230, 470)
grit = band(90, 200)
height = 0.0105 * amp * wave + 0.0016 * soft + 0.00022 * grit + 0.00012 * grain

# Colour: one golden sand, the troughs a touch deeper and warmer, paler dry sand on the crests, and
# fine grain speckle. Low contrast at the tile's own scale, so a repeat has nothing to show.
pale, deep = to_linear(srgb("#fad898")), to_linear(srgb("#e0b066"))
t = np.clip(0.5 + 0.34 * amp * (2 * wave - 1) + 0.03 * soft + 0.05 * grit, 0, 1)[..., None]
rgb = deep + (pale - deep) * t
rgb = rgb * (1.0 + 0.045 * np.clip(grain, -2.5, 2.5) + 0.02 * np.clip(grit, -2.5, 2.5))[..., None]
dark = np.clip((band(150, 330) - 2.35) / 0.5, 0, 1)[..., None]  # sparse darker grains
rgb = np.clip(rgb * (1 - 0.35 * dark), 0, 1)
rough = np.clip(0.90 - 0.03 * t[..., 0] + 0.012 * grain, 0.8, 0.97)

d = 1.0 / PX_M
gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * d)
gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * d)
n = np.stack([-gx, -gy, np.ones_like(gx)], -1)
n /= np.linalg.norm(n, axis=-1, keepdims=True)

out.mkdir(parents=True, exist_ok=True)
ones = np.ones((SIZE, SIZE))


def write(channel: str, planes: list, non_color: bool = True) -> None:
    px = np.stack(planes, -1).reshape(-1, 4).astype(np.float32)
    bake.write_png(SIZE, px, out / f"{SET}.{channel}.png", non_color=non_color)


enc = to_srgb(rgb)
write("albedo", [enc[..., 0], enc[..., 1], enc[..., 2], ones], non_color=False)
write("normal", [n[..., 0] * 0.5 + 0.5, n[..., 1] * 0.5 + 0.5, n[..., 2] * 0.5 + 0.5, ones])
write("orm", [ones, rough, 0 * ones, ones])

lum = rgb.mean(-1)
zl = (lum - lum.mean()) / lum.std()
stats = {"albedoMeanLinear": [round(float(x), 4) for x in rgb.reshape(-1, 3).mean(0)],
         "lumStdOverMean": round(float(lum.std() / lum.mean()), 4), "roughMean": round(float(rough.mean()), 4),
         "slopeP95": round(float(np.percentile(np.hypot(gx, gy), 95)), 4),
         "mirrorCorrelation": {"flipU": round(float((zl * zl[:, ::-1]).mean()), 4),
                               "flipV": round(float((zl * zl[::-1, :]).mean()), 4)}}
print(f"{SET}: {stats}")
bake.write_bake_report(str(out / "bake-report.json"),
                       generator=GENERATOR.relative_to(export.REPO).as_posix(),
                       generatorSha256=bake.sha256_file(GENERATOR),
                       set=SET, size=SIZE, tileM=TILE_M, device="numpy", samples=0, method="numpy-drawn",
                       stats=stats)
