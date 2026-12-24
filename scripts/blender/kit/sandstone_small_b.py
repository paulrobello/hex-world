"""sandstone_small_b: a longer, lower layered sandstone, about 1.2 m by 0.7 m and 0.4 m tall. Scatter
variant of sandstone_small (assets-source/refs/desert) on sandstone_large's atlas: `_sandstone`.
make kit-build PIECE=sandstone_small_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _sandstone

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
from _sandstone import Bed

_sandstone.build(
    "sandstone_small_b", OUT, __file__, semi=(0.70, 0.40), joints=7, bury=0.2, columns=22, wave=0.014, worn=0.045,
    lod2_beds=(0, 1, 2),
    beds=[Bed(0.13, 1.0, (0.0, 0.0), 2, ((280, 0.07),), None, (0.03, 0.05)),
          Bed(0.22, 0.90, (-0.06, 0.02), 4, ((240, 0.05), (20, 0.05)), None, (0.05, 0.05)),
          Bed(0.40, 0.72, (-0.10, 0.03), 3, ((300, 0.06),), (0.55, 260, 110, 0.022), (0.08, 0.06))])
