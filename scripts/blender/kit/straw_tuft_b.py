"""straw_tuft_b: a pair of small dry straw tufts, about 1.1 m across. Scatter variant of straw_tuft on its atlas
(assets-source/refs/desert ref-1). Runtime scatter prop on a tile's rim, scripted, no Cycles bake:
`_straw_tuft`. make kit-build PIECE=straw_tuft_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _straw_tuft

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_straw_tuft.build("straw_tuft_b", OUT, __file__, ((-0.08, 0.02, 0.37, 0.40), (0.38, -0.20, 0.27, 0.27)), 0.45)
