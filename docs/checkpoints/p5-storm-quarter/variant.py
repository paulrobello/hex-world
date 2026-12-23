#!/usr/bin/env python3
"""Makes a tree that draws the storm clouds another way with the same binary, for the timing runs and
the comparison stills: the shaders are read from the checkout's `assets/`, so a variant is a copy of
that folder with `cloud_at` of `sky.wesl` changed. Nothing here ships.

- `bilinear`: the quarter-resolution opacity through one bilinear fetch, as the first prototype drew it.
- `field`: the optical-depth fetch of `cloud_at` alone, no pixel evaluating its own lobes.
- `edge-LO-HI`: `cloud_at` with those edge thresholds in hundredths (`edge-12-24`).

Usage: python3 variant.py <name> <checkout> <new directory>
"""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys


def rewrite(src: str, name: str) -> str:
    if name.startswith("edge-"):
        lo, hi = (int(v) / 100 for v in name.split("-")[1:])
        src, a = re.subn(r"(const CLOUD_EDGE_LO: f32 = )[^;]+", rf"\g<1>{lo}", src)
        src, b = re.subn(r"(const CLOUD_EDGE_HI: f32 = )[^;]+", rf"\g<1>{hi}", src)
        assert (a, b) == (1, 1), "the thresholds moved"
        return src
    fetch = {
        "field": "sky_cloud_decode(t)",
        "bilinear": "vec2(-log(max(1.0 - t.x, 1.0e-7)), t.y / max(t.x, 1.0e-5))",
    }[name]
    start = src.index("    // Four bilinear fetches")
    end = src.index("    return cloud;\n}\n", start)
    body = f"""    let t = textureSampleLevel(cloud_target, cloud_sampler, uv, 0.0);
    let cloud = sky_cloud_resolve({fetch}, veil, visible);
"""
    return src[:start] + body + src[end:]


def main(name: str, checkout: str, out: str) -> None:
    src, dst = pathlib.Path(checkout), pathlib.Path(out)
    (dst / "target/release").mkdir(parents=True)
    subprocess.run(["cp", "-cR", str(src / "assets"), str(dst / "assets")], check=True)
    subprocess.run(
        [
            "cp",
            "-c",
            str(src / "target/release/hex-world"),
            str(dst / "target/release/"),
        ],
        check=True,
    )
    sky = dst / "assets/shaders/sky.wesl"
    sky.write_text(rewrite(sky.read_text(), name))


if __name__ == "__main__":
    main(*sys.argv[1:4])
