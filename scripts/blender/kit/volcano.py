"""volcano: the 7-cell mega-tile volcano at rest, with its lava as the separate part `volcano_lava_lod<n>`
(P6, docs/superpowers/specs/2026-12-23-volcano-design.md; refs approved: assets-source/refs/volcano).
Kind hero, pack hero, KTX2 class hero. The form is `_volcano`, the pipeline `_massif.build`:
make kit-build PIECE=volcano."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _volcano

_volcano.build(pathlib.Path(sys.argv[sys.argv.index("--") + 1]), __file__)
