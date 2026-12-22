"""crater: a single-tile landform (P6, owner PQ16 2026-12-21, refs approved: assets-source/refs/crater/ref-1.jpg),
kind base, KTX2 class piece, pack hero. An old impact crater sunk in a meadow hex; the form is
`_crater.COMMON` and the pipeline `_massif.build` through `_crater`: make kit-build PIECE=crater."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _crater

_crater.build("crater", pathlib.Path(sys.argv[sys.argv.index("--") + 1]), __file__)
