"""shrub_desert_b: a rounder, lower dry shrub, about 0.9 m across. Scatter variant of shrub_desert
(assets-source/refs/desert) on its atlas: `_shrub_desert`. make kit-build PIECE=shrub_desert_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _shrub_desert

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_shrub_desert.build("shrub_desert_b", OUT, __file__, count=14, length=0.40, size=0.25)
