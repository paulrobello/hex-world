"""straw_tuft: a low clump of four dry straw tufts, about 1.7 m across
(assets-source/refs/desert ref-1). Runtime scatter prop on a tile's rim, scripted, no Cycles bake:
`_straw_tuft`. make kit-build PIECE=straw_tuft"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _straw_tuft

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_straw_tuft.build("straw_tuft", OUT, __file__, ((0.0, 0.0, 0.46, 0.50), (0.52, 0.22, 0.34, 0.37), (-0.42, 0.34, 0.33, 0.34), (0.08, -0.52, 0.30, 0.30)), 0.62)
