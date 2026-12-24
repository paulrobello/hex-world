"""shrub_desert: a sparse grey-green dry shrub about 1 m across (assets-source/refs/desert ref-3, leafier
toward ref-1). Runtime scatter prop, scripted, no Cycles bake: `_shrub_desert`.
make kit-build PIECE=shrub_desert"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _shrub_desert

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_shrub_desert.build("shrub_desert", OUT, __file__, count=17, length=0.52, size=0.27)
