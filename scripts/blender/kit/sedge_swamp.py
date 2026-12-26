"""sedge_swamp: a rounded tussock of long arching dark green sedge, about 0.7 m tall
(assets-source/refs/swamp ref-3). Runtime scatter prop, scripted, no Cycles bake: `_sedge_swamp`.
make kit-build PIECE=sedge_swamp"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _sedge_swamp

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_sedge_swamp.build("sedge_swamp", OUT, __file__, r=0.50, h=0.83, collider_r=0.42)
