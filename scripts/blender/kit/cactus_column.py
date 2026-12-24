"""cactus_column: the single-stem column of ref-3 (assets-source/refs/desert), 2.5 m, twelve ribs.
Runtime scatter prop, scripted, on cactus_saguaro's atlas: `_cactus`. make kit-build PIECE=cactus_column"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _cactus

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_cactus.build_columnar("cactus_column", OUT, __file__, height=2.5, r=0.27, ribs=12, v_per_m=0.55, bury=0.2,
                       lean=0.035, trunk_rows=5, fin=0.055)
