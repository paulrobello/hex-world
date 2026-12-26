"""swamp_tuft: a standing clump of tall dark grass, about 1 m tall and 1.6 m across (assets-source/refs/swamp
ref-1). Runtime scatter prop on a swamp's rim, on sedge_swamp's atlas, scripted, no Cycles bake: `_swamp_tuft`.
make kit-build PIECE=swamp_tuft"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _swamp_tuft

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_swamp_tuft.build("swamp_tuft", OUT, __file__, ((-0.12, 0.10, 0.40, 1.10), (0.44, -0.14, 0.33, 0.80), (-0.26, -0.44, 0.30, 0.62)), 0.55)
