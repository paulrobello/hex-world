"""sandstone_small: the small layered sandstone of ref-3 (assets-source/refs/desert), about 1 m across and
0.6 m tall. Runtime scatter prop, scripted, on sandstone_large's atlas: `_sandstone`.
make kit-build PIECE=sandstone_small"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _sandstone

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
from _sandstone import Bed

_sandstone.build(
    "sandstone_small", OUT, __file__, semi=(0.60, 0.46), joints=6, bury=0.2, columns=22, wave=0.012, worn=0.045,
    lod2_beds=(0, 2, 3),
    beds=[Bed(0.17, 1.0, (0.0, 0.0), 2, ((250, 0.06),), (0.72, 300, 90, 0.022), (0.04, 0.03)),
          Bed(0.30, 0.88, (-0.03, 0.02), 3, ((315, 0.07),), None, (0.05, 0.03)),
          Bed(0.36, 0.76, (0.03, 0.05), 4, ((210, 0.04),), None, (0.05, 0.04)),
          Bed(0.52, 0.70, (0.02, 0.05), 3, ((280, 0.07), (150, 0.05)), None, (0.09, 0.07))])
