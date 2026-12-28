"""town_crossing_center: the town street with a zebra crossing and a dropped kerb on each side. Contract, geometry,
paint and builder: _town_crossing.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _town_crossing

# LOD2 (the dip and the bars on one road segment) sets LOD0's floor.
_town_crossing.build("town_crossing_center", __file__, 1600, (12, 5, 1))
