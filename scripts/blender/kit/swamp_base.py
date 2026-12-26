"""swamp_base: the swamp's ground without pools: wet peat under moss, in low mounds and shallow hollows.
Builder and contract: _swamp_base.py, _swamp_ground.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _swamp_base

_swamp_base.build("swamp_base", __file__, pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
