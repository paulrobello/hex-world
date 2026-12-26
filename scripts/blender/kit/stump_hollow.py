"""stump_hollow: the swamp's thick rotten stump, hollow, with a mossy rim, about 1.1 m tall
(assets-source/refs/swamp ref-3). Runtime scatter prop on dead_tree's atlas: `_deadwood`.
make kit-build PIECE=stump_hollow"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _deadwood as dw

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

SPEC = dw.Spec(
    height=1.1, radius=(0.46, 0.44), flare=0.74, fall=1.75,
    roots=[(-95, 0.92, 0.24), (-20, 0.98, 0.25), (48, 0.88, 0.23), (122, 0.94, 0.24), (196, 1.00, 0.26)],
    rim=[(0.03, 0.94), (0.10, 1.03), (0.18, 0.92), (0.28, 1.05), (0.36, 1.0), (0.46, 1.10), (0.56, 1.02), (0.66, 0.88), (0.76, 1.02), (0.86, 1.06), (0.94, 0.90)],
    rows=[(0.0, 0.0), (0.80, 299.0), (1.10, 186.0)],  # up FOOT, then back down it: the rim's moss hangs in tongues too
    shaft=((0.80,), (0.80,), (0.80,)),
    bend=[(1.1, 0.02, 0.0)], hollow=(0.74, 0.50), bury=0.32, web=0.16, lump=0.05, moss_rim=True)
dw.tree("stump_hollow", OUT, __file__, SPEC, [], (0.72, 1.0))
