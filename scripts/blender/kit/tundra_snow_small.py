"""tundra_snow_small: a patch of old snow in the tundra's hollows, up to 2.6 m across. Built by `_tundra_snow.py`."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _tundra_snow

_tundra_snow.build("tundra_snow_small", 1.3, 0.03, (24, 16, 9), __file__, pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
