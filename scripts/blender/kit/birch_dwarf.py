"""birch_dwarf: a dwarf birch, a wide low shrub about 1 m tall (assets-source/refs/tundra ref-3, owner TUQ2).
Runtime scatter prop, scripted, no Cycles bake: `_birch`. It owns the birch atlas.
make kit-build PIECE=birch_dwarf"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _birch

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
# (azimuth, elevation, length, root distance, radius, twigs)
_birch.build("birch_dwarf", OUT, __file__, size=0.17, tall=1.0, stems=[
    (8, 22, 0.98, 0.08, 0.017, 4), (52, 44, 0.86, 0.09, 0.015, 3), (98, 58, 0.86, 0.06, 0.016, 4),
    (140, 36, 0.88, 0.10, 0.015, 3), (186, 20, 1.00, 0.07, 0.018, 4), (228, 46, 0.82, 0.10, 0.014, 3),
    (274, 32, 0.80, 0.08, 0.015, 4), (318, 48, 0.86, 0.09, 0.015, 3), (30, 74, 0.90, 0.02, 0.016, 4),
    (205, 72, 0.84, 0.04, 0.015, 3)])
