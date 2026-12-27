"""town_junction_center: road_junction_center's road with a stone pavement round each of its three corners and a
paved forecourt to the corner building's threshold. Contract, paving and builder: _town_junction.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _town_junction

# LOD2 (the road's 147 and the six rounded ends) sets LOD0's floor; the road keeps road_junction_center's segments.
_town_junction.build("town_junction_center", __file__, 2610, (28, 10, 1))
