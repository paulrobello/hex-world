"""sedge_tuft_b: a pair of olive sedge tufts, about 1.4 m across. Scatter variant of sedge_tuft on its atlas
(assets-source/refs/tundra ref-1). Runtime scatter prop on a tile's rim, scripted, no Cycles bake:
`_sedge_tuft`. make kit-build PIECE=sedge_tuft_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _sedge_tuft

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_sedge_tuft.build("sedge_tuft_b", OUT, __file__, ((-0.12, 0.04, 0.47, 0.45), (0.42, -0.20, 0.34, 0.33)), 0.45)
