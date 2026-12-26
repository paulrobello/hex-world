"""swamp_pool_base: the swamp's ground with three still pools, whose water the engine draws (water contract 3c).
Builder and contract: _swamp_base.py, _swamp_ground.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _swamp_base

_swamp_base.build("swamp_pool_base", __file__, pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
