"""How far the picture moves between two captured frames, as the mean change of a pixel (of 255), and the worst 32 px
block: python3 measure.py <dir> <prefix>. A cut shows as one big step."""
import pathlib
import sys

import numpy as np
from PIL import Image

files = sorted(pathlib.Path(sys.argv[1]).glob(sys.argv[2] + "-[0-9][0-9][0-9].*"))
frames = [np.asarray(Image.open(f).convert("RGB"), dtype=np.float32) for f in files]
steps = []
for a, b in zip(frames, frames[1:]):
    d = np.abs(b - a).mean(axis=2)
    h, w = (n // 32 * 32 for n in d.shape)
    steps.append((d.mean(), d[:h, :w].reshape(h // 32, 32, w // 32, 32).mean(axis=(1, 3)).max()))
mean, block = np.array(steps).T
print(f"{len(files)} frames: mean step median {np.median(mean):.2f} worst {mean.max():.2f} at {mean.argmax()}; "
      f"block step median {np.median(block):.1f} worst {block.max():.1f} at {block.argmax()}")
