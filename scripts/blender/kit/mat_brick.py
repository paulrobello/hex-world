"""Tileable 'brick' PBR set (D2: 1024² over 2 m = 512 px/m): the warm red Victorian brick of the factory
tile (P6, owner PQ14 O1: "ref-2 for the brick, window and chimney detail"; refs assets-source/refs/factory).

Stretcher (running) bond, as ref-2: 9 bricks per course and 26 courses per 2 m tile (a 0.222 x 0.077 m
pitch, a 10 mm mortar joint), each course offset by half a brick from the one below. Both counts are
whole and the course count is even, so the tile wraps on both axes by construction. Every brick takes
its own tone (warm reds, a few darker overfired and paler salmon ones), a soft per-brick bump with a
chamfered arris, fine fired-clay mottling and the odd chip; the mortar is pale grey-buff, recessed
4 mm (normal and an albedo cavity term). Drawn in numpy as `mat_litter.py` is: every noise field is
band-limited white noise filtered in the FFT domain, so it is periodic too.

Mapping: kit walls sample tileable sets in world space (`kit_common.wesl` `tile_frame`): on a vertical
face U runs along the wall and V = -height / tileM, so tile rows are courses on every wall at any yaw.
A curved surface (the chimney) maps the set on UV0 through `tileUvScale` instead. Arrays are in
Blender pixel order (row 0 = v 0); the normal is OpenGL tangent space (+Y = +v). AO = 1 like every
tileable set (the piece's masks carry AO)."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from lib import bake, export, scene

SET, SIZE, TILE_M = "brick", 1024, 2.0
PX_M = SIZE / TILE_M
PER_COURSE, COURSES = 9, 26
JOINT_M = 0.010
GENERATOR = pathlib.Path(__file__).resolve()
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
scene.reset_scene(f"mat_{SET}")
rng = np.random.default_rng(int.from_bytes(SET.encode(), "big"))
assert COURSES % 2 == 0, "running bond wraps vertically only with an even course count"


def srgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255


def pnoise(lo: float, hi: float) -> np.ndarray:
    """Periodic band-limited noise, mean 0.5, std about 0.18: white noise kept between lo and hi
    cycles per tile."""
    f = np.fft.fftfreq(SIZE) * SIZE
    r = np.hypot(*np.meshgrid(f, f))
    spec = np.fft.fft2(rng.standard_normal((SIZE, SIZE)))
    spec *= np.exp(-0.5 * ((r - (lo + hi) / 2) / max((hi - lo) / 2, 1e-6)) ** 2)
    n = np.real(np.fft.ifft2(spec))
    n = (n - n.mean()) / (n.std() + 1e-9)
    return np.clip(0.5 + 0.18 * n, 0.0, 1.0).astype(np.float32)


# Pixel centres in tile units (0..1). Row index = v. v grows upward on a wall (V = -y / tileM in the
# shader samples the image upside down relative to height, which a symmetric bond does not mind).
u = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE
U, V = np.meshgrid(u, u)
course = np.floor(V * COURSES).astype(np.int32)
cv = V * COURSES - course  # 0..1 within the course
shift = np.where(course % 2 == 1, 0.5, 0.0)
bu = U * PER_COURSE + shift
brick = np.floor(bu).astype(np.int32) % PER_COURSE
cu = bu - np.floor(bu)  # 0..1 along the brick
# Distance (m) from the nearest joint centreline, across and along.
pitch_u, pitch_v = TILE_M / PER_COURSE, TILE_M / COURSES
du = np.minimum(cu, 1 - cu) * pitch_u
dv = np.minimum(cv, 1 - cv) * pitch_v
edge = np.minimum(du, dv)  # m from the brick's nearest joint centreline
half_j = JOINT_M / 2
# Ragged joint edge: the arris is not a ruler line.
rag = (pnoise(60, 160) - 0.5) * 0.004
in_brick = edge > half_j + rag

# Per-brick tone and bump: a hash of (course, brick) through a seeded table.
ids = course * PER_COURSE + brick
n_ids = COURSES * PER_COURSE
TONES = [srgb(c) for c in ("#9c4a32", "#a8553a", "#8f4230", "#b15f42", "#97503a", "#a24c34", "#87402c")]
tone_idx = rng.integers(len(TONES), size=n_ids)
tone = np.stack([TONES[i] for i in tone_idx])
tone *= rng.uniform(0.9, 1.08, size=(n_ids, 1)).astype(np.float32)
special = rng.random(n_ids)
# Few and mild: a 2 m tile repeats, and strong specials line up into diagonal streaks at distance.
tone[special < 0.035] *= np.array([0.8, 0.76, 0.78], np.float32)       # darker overfired bricks
tone[(special >= 0.035) & (special < 0.07)] = srgb("#b8694a")          # paler salmon
tone = np.clip(tone, 0, 1)
rgb_brick = tone[ids]
mottle = pnoise(80, 300)
speck = pnoise(250, 480)
rgb_brick = rgb_brick * (0.86 + 0.28 * mottle[..., None]) * (0.95 + 0.1 * speck[..., None])
# Soot and weathering: a faint large-scale variation so a wall does not read as wallpaper.
weather = pnoise(3, 9)
rgb_brick *= (0.92 + 0.16 * weather[..., None])

mortar_n = pnoise(120, 400)
rgb_mortar = (srgb("#a69f8f") + (srgb("#c2bba9") - srgb("#a69f8f")) * mortar_n[..., None]) * (0.9 + 0.1 * weather[..., None])

# Height (m): mortar recessed 4 mm, the brick face domed 1 mm with a chamfered 3 mm arris.
arris = np.clip((edge - half_j - rag) / 0.006, 0, 1)
face = 0.0008 * (mottle - 0.5) + 0.0005 * (pnoise(20, 50)[...] - 0.5)
height = np.where(in_brick, 0.004 * np.sqrt(arris) + face, 0.0).astype(np.float32)
# Chips: a few bricks lose a corner.
chips = rng.integers(0, n_ids, size=n_ids // 20)
chip_mask = np.isin(ids, chips) & (cu > 0.86) & (cv > 0.62) & in_brick
height = np.where(chip_mask, height * 0.35, height)
rgb = np.where(in_brick[..., None], rgb_brick, rgb_mortar)
rgb = np.where(chip_mask[..., None], rgb * 0.9, rgb)
rough = np.where(in_brick, 0.82 + 0.1 * mottle, 0.93).astype(np.float32)

# Cavity darkening in the albedo where the surface sits below its neighbourhood (the joints).
blur = height.copy()
for _ in range(3):
    blur = (blur + np.roll(blur, 2, 0) + np.roll(blur, -2, 0) + np.roll(blur, 2, 1) + np.roll(blur, -2, 1)) / 5
cav = np.clip((blur - height) / 0.003, 0, 1)
rgb = np.clip(rgb * (1 - 0.3 * cav[..., None]), 0, 1)

d = 1.0 / PX_M
gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * d)
gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * d)
k = 0.6
n = np.stack([-gx * k, -gy * k, np.ones_like(gx)], -1)
n /= np.linalg.norm(n, axis=-1, keepdims=True)

out.mkdir(parents=True, exist_ok=True)
ones = np.ones((SIZE, SIZE), np.float32)
albedo = np.concatenate([rgb, ones[..., None]], -1).reshape(-1, 4)
bake.write_png(SIZE, albedo, out / f"{SET}.albedo.png", non_color=False)
bake.write_png(SIZE, np.concatenate([n * 0.5 + 0.5, ones[..., None]], -1).reshape(-1, 4),
               out / f"{SET}.normal.png")
bake.write_png(SIZE, np.stack([ones, rough, 0 * ones, ones], -1).reshape(-1, 4), out / f"{SET}.orm.png")

# Self-review numbers: the wrap is exact by construction; the mirror correlation must stay low.
lum = rgb.mean(-1)
z = (lum - lum.mean()) / (lum.std() + 1e-9)
wrap = {"u": float(np.abs(lum[:, 0] - lum[:, -1]).mean()), "v": float(np.abs(lum[0] - lum[-1]).mean())}
mirror = {"flipU": float((z * z[:, ::-1]).mean()), "flipV": float((z * z[::-1, :]).mean())}
stats = {"albedoMeanSrgb": [round(float(x), 4) for x in rgb.reshape(-1, 3).mean(0)],
         "brickCover": round(float(in_brick.mean()), 4), "roughMean": round(float(rough.mean()), 4),
         "wrapEdgeLumaDiff": {k_: round(v, 4) for k_, v in wrap.items()},
         "mirrorCorrelation": {k_: round(v, 4) for k_, v in mirror.items()},
         "pitchM": [round(pitch_u, 4), round(pitch_v, 4)]}
print(f"{SET}: {stats}")
bake.write_bake_report(str(out / "bake-report.json"),
                       generator=GENERATOR.relative_to(export.REPO).as_posix(),
                       generatorSha256=bake.sha256_file(GENERATOR),
                       set=SET, size=SIZE, tileM=TILE_M, device="numpy", samples=0, method="numpy-drawn",
                       stats=stats)
