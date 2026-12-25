"""tundra_tundra_edge_t00: open moss over tundra_base's grass rim where two tundra tiles touch, authored
for edge 0 and drawn at any of the six. Contract, corner variants and builder: _tundra_ground.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _tundra_ground

_tundra_ground.build_edge("tundra_tundra_edge_t00", False, False, __file__,
                          pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
