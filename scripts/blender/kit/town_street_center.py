"""town_street_center: the straight road through the hex centre with a stone pavement on each side, out
to |x| = 13 with rounded ends. Contract, paving and builder: _town_street.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _town_street

# LOD1 (the pavement's joints and the road's 5 segments) sets LOD0's floor; the road keeps road_straight_center's
# segments.
_town_street.build_center("town_street_center", __file__, 1080, (12, 5, 1))
