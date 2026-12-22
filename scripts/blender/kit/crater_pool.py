"""crater_pool: the crater's pool variant (P6, owner CR5 O1 2026-12-21, refs approved: assets-source/refs/crater/ref-2.jpg),
kind base, KTX2 class piece, pack hero. The crater bowl with a still pool basin on its floor, whose water the engine
draws; the form is `_crater_pool` over `_crater`: make kit-build PIECE=crater_pool."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _crater_pool

_crater_pool.build(pathlib.Path(sys.argv[sys.argv.index("--") + 1]), __file__)
