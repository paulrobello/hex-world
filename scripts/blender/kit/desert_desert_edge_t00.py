"""desert_desert_edge_t00: open sand over desert_base's grass rim where two desert tiles touch, authored
for edge 0 and drawn at any of the six. Contract, corner variants and builder: _desert_ground.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _desert_ground

_desert_ground.build_edge("desert_desert_edge_t00", False, False, __file__, pathlib.Path(sys.argv[sys.argv.index("--") + 1]))
