"""sandstone_large: the broad layered sandstone of ref-3 (assets-source/refs/desert), about 3 m across and
1 m tall, four thick beds with partings that die out along them. Runtime scatter prop, scripted, no Cycles bake:
`_sandstone`. It owns the sandstone atlas. make kit-build PIECE=sandstone_large"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _sandstone

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
from _sandstone import Bed

_sandstone.build(
    "sandstone_large", OUT, __file__, semi=(1.72, 1.2), joints=6, bury=0.4, columns=30, wave=0.02, worn=0.085,
    lod2_beds=(0, 1, 3),
    beds=[Bed(0.34, 1.0, (0.0, 0.0), 0, ((262, 0.12), (15, 0.08)), (0.60, 230, 95, 0.05), (0.02, 0.03)),
          Bed(0.50, 0.86, (-0.12, 0.10), 2, ((300, 0.12),), None, (0.05, 0.04)),
          Bed(0.80, 0.74, (0.10, 0.16), 1, ((286, 0.12), (165, 0.10)), (0.40, 300, 100, 0.045), (0.05, 0.05)),
          Bed(0.91, 0.62, (-0.04, 0.10), 4, ((240, 0.14), (335, 0.12)), None, (0.05, 0.05))])
