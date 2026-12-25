"""sedge_tuft: a low clump of four olive sedge tufts, about 2 m across (assets-source/refs/tundra ref-1).
Runtime scatter prop on a tile's rim, scripted, no Cycles bake: `_sedge_tuft`.
make kit-build PIECE=sedge_tuft"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _sedge_tuft

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_sedge_tuft.build("sedge_tuft", OUT, __file__, ((0.05, -0.04, 0.50, 0.48), (0.55, 0.36, 0.40, 0.40), (-0.50, 0.30, 0.43, 0.43), (-0.16, -0.58, 0.36, 0.34)), 0.62)
