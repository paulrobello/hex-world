"""dead_tree_broken: the swamp's leaning trunk, snapped to a jagged hollow end 3 m up (assets-source/refs/swamp
ref-3, owner SWQ3 O1). Runtime scatter prop on dead_tree's atlas: `_deadwood`.
make kit-build PIECE=dead_tree_broken"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _deadwood as dw

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

SPEC = dw.Spec(
    height=3.0, radius=(0.33, 0.245), flare=0.85,
    roots=[(-100, 0.78, 0.22), (-15, 0.80, 0.22), (75, 0.72, 0.20), (172, 0.98, 0.25)],
    rim=[(0.0, 2.42), (0.05, 2.18), (0.10, 2.44), (0.16, 2.24), (0.25, 2.62), (0.31, 2.50), (0.38, 2.92), (0.46, 3.0), (0.50, 2.72), (0.56, 2.90), (0.62, 2.50), (0.70, 2.66), (0.80, 2.32), (0.90, 2.50)],
    rows=[(0.0, 330.0), (0.98, 515.0), (2.05, 301.0), (3.0, 495.0)], foot_row=302.0,
    shaft=((0.98, 1.34, 1.70, 2.05), (0.98, 1.50, 2.05), (1.6,)),
    bend=[(0.5, 0.05, 0.0), (1.2, 0.26, 0.03), (2.2, 0.66, 0.02), (3.0, 1.00, -0.02)], hollow=(0.66, 0.55), bury=0.34, lump=0.07)
BRANCHES = [
    dw.Branch(170, [(0.08, 0, 1.58), (0.44, 0.02, 1.86), (0.62, 0.0, 2.16), (0.86, -0.04, 2.40)], (0.105, 0.050), 280, ((0, 1, 3), (0, 3))),
    dw.Branch(-8, [(0.10, 0, 1.12), (0.38, 0.0, 1.20), (0.58, 0.03, 1.32)], (0.075, 0.045), 420, ((0, 2), None)),
    dw.Branch(10, [(0.08, 0, 1.98), (0.32, 0.0, 2.08), (0.46, 0.02, 2.18)], (0.065, 0.042), 520, ((0, 2), None)),
]
dw.tree("dead_tree_broken", OUT, __file__, SPEC, BRANCHES, (0.58, 1.8))
