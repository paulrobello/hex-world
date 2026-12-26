"""swamp_swamp_edge_t00: open peat and moss over a swamp base's grass rim where two swamp tiles touch, authored
for edge 0 and drawn at any of the six. Builder and contract: _swamp_edge.py, _swamp_ground.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _swamp_edge

_swamp_edge.build("swamp_swamp_edge_t00", False, False, __file__,
                  pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
