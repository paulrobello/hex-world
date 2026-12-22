"""mountain: the 7-cell mega-tile snow-capped granite mountain of about 60 m (P6, owner PQ17 O1 2026-12-21,
refs approved: assets-source/refs/mountain). Kind hero, pack hero, KTX2 class hero. The form and the
snow cap are `_mountain`, the pipeline `_massif.build`: make kit-build PIECE=mountain."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _mountain

_mountain.build(pathlib.Path(sys.argv[sys.argv.index("--") + 1]), __file__)
