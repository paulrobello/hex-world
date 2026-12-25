"""tundra_snow: a patch of old snow in the tundra's hollows, up to 5.8 m across. Built by `_tundra_snow.py`."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _tundra_snow

_tundra_snow.build("tundra_snow", 2.9, 0.05, (36, 24, 12), __file__, pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
