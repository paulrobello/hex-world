"""birch_dwarf_b: a smaller, lopsided dwarf birch about 0.7 m tall, two thick stems leaning apart
(assets-source/refs/tundra ref-3). Scatter variant of birch_dwarf on its atlas: `_birch`.
make kit-build PIECE=birch_dwarf_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _birch

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
# (azimuth, elevation, length, root distance, radius, twigs)
_birch.build("birch_dwarf_b", OUT, __file__, size=0.155, tall=0.7, cards=(6, 4, 1), stems=[
    (25, 50, 0.76, 0.02, 0.022, 6), (75, 68, 0.62, 0.05, 0.016, 4), (168, 42, 0.52, 0.05, 0.014, 4),
    (-22, 20, 0.70, 0.12, 0.018, 5), (262, 48, 0.46, 0.06, 0.013, 3)])
