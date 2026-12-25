"""Tileable 'moss' PBR set (1024² over 4 m = 256 px/m, as sand): the tundra's short springy carpet of
brown-green and olive moss, crumbs of pale grey-green lichen and small rusty patches (refs tundra/ref-1).

Drawn in numpy like `mat_sand.py`: every field is white noise filtered in the FFT domain, so the tile is
periodic on both axes by construction. Lichen and rust stay small and evenly spread, because anything
bigger than about half a metre would show the 4 m repeat; the larger patches and tones come from
the shader. `kit_common.wesl` `mottle` gathers the lichen in patches in the world's frame. The relief is gentle on purpose: winter snow lies by the normal's up component
(`kit_material.wesl`, from 0.85), and steeper tufts would leave it speckled.

Arrays are in Blender pixel order (row 0 = v 0); the normal is OpenGL tangent space (+Y = +v). AO = 1
like every tileable set. The albedo's mean is part of the contract with `_tundra_ground.py` (MOSS_MEAN)."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from lib import bake, export, scene

SET, SIZE, TILE_M = "moss", 1024, 4.0
PX_M = SIZE / TILE_M
GENERATOR = pathlib.Path(__file__).resolve()
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
scene.reset_scene(f"mat_{SET}")
rng = np.random.default_rng(int.from_bytes(SET.encode(), "big"))

f = np.fft.fftfreq(SIZE) * SIZE
FR = np.hypot(*np.meshgrid(f, f))


def srgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float64) / 255


def to_linear(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055)


def cloud(lo: float, hi: float, power: float = 1.0) -> np.ndarray:
    """Unit-variance noise from `lo` to `hi` cycles per tile, falling off as 1 / frequency^power: a broad
    band, because a narrow one draws worms."""
    r = np.maximum(FR, 1e-6)
    gain = r ** -power / (1.0 + (lo / r) ** 6) / (1.0 + (r / hi) ** 6)
    n = np.real(np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIZE, SIZE))) * gain))
    return (n - n.mean()) / (n.std() + 1e-12)


def step(a: float, b: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def mix(a: np.ndarray, b: np.ndarray, t: np.ndarray) -> np.ndarray:
    return a + (b - a) * t[..., None]


# The carpet: tufts a few centimetres to a hand across with fine sprigs on them, and slow swells.
tuft, sprig, grain, swell = cloud(22, 160, 0.9), cloud(110, 420, 0.5), cloud(300, 500, 0.0), cloud(3, 14)
carpet = 0.5 + 0.5 * np.tanh(0.62 * tuft + 0.42 * sprig)
# Lichen: crumbs gathered in ragged clumps up to about half a metre. Rust: a few soft low patches.
crumb = cloud(50, 300, 0.6)
lichen = step(1.0, 1.55, cloud(9, 60, 1.0) + 0.42 * crumb) * step(-1.1, 0.3, crumb)
rust = step(1.75, 2.5, cloud(9, 50, 1.2) + 0.25 * sprig) * (1.0 - lichen)

deep, olive, brown = (to_linear(srgb(h)) for h in ("#40381a", "#6f692e", "#735c28"))
tip, pale, red = (to_linear(srgb(h)) for h in ("#8c8140", "#c3c4a6", "#94492a"))
hue = np.clip(0.55 + 0.34 * swell + 0.12 * cloud(12, 60), 0, 1)
rgb = mix(deep, mix(olive, brown, hue), step(0.0, 0.7, carpet))
rgb = mix(rgb, np.broadcast_to(tip, rgb.shape), 0.5 * step(0.6, 1.0, carpet))
rgb = mix(rgb, red * (0.5 + 0.8 * carpet)[..., None], 0.8 * rust)
rgb = mix(rgb, pale * (0.6 + 0.45 * step(-1.2, 1.4, crumb))[..., None], 0.85 * lichen)
rgb = np.clip(rgb * (1.0 + 0.05 * np.clip(grain, -2.5, 2.5) + 0.05 * np.clip(swell, -2, 2))[..., None], 0, 1)
rough = np.clip(0.93 - 0.03 * carpet + 0.01 * grain, 0.86, 0.98)

height = 0.011 * carpet + 0.0035 * lichen * (0.6 + 0.4 * np.tanh(crumb)) + 0.003 * swell
d = 1.0 / PX_M
gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * d)
gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * d)
slope = np.hypot(gx, gy)
soft = 0.4 * np.tanh(slope / 0.4) / np.maximum(slope, 1e-9)  # no slope past 22 degrees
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
write("orm", [ones, rough, 0 * ones, ones])

lum = rgb.mean(-1)
zl = (lum - lum.mean()) / lum.std()
stats = {"albedoMeanLinear": [round(float(x), 4) for x in rgb.reshape(-1, 3).mean(0)],
         "lumStdOverMean": round(float(lum.std() / lum.mean()), 4), "roughMean": round(float(rough.mean()), 4),
         "slopeP95": round(float(np.percentile(slope * soft, 95)), 4),
         "upP05": round(float(np.percentile(n[..., 2], 5)), 4),
         "lichenShare": round(float(lichen.mean()), 4), "rustShare": round(float(rust.mean()), 4),
         "mirrorCorrelation": {"flipU": round(float((zl * zl[:, ::-1]).mean()), 4),
                               "flipV": round(float((zl * zl[::-1, :]).mean()), 4)}}
print(f"{SET}: {stats}")
bake.write_bake_report(str(out / "bake-report.json"),
                       generator=GENERATOR.relative_to(export.REPO).as_posix(),
                       generatorSha256=bake.sha256_file(GENERATOR),
                       set=SET, size=SIZE, tileM=TILE_M, device="numpy", samples=0, method="numpy-drawn",
                       stats=stats)
