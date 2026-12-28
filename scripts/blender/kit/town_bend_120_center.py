"""town_bend_120_center: road_bend_120_center's road with a stone pavement on both sides, and paved forecourts to the
thresholds of one building inside the bend and three outside. Contract, paving and builder: _town_bend_wide.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _town_bend_wide

# LOD2 (the road's 62, the four rounded ends and the fronts) sets LOD0's floor; the road keeps road_bend_120_center's
# segments.
_town_bend_wide.build("town_bend_120_center", __file__, 1680, (16, 7, 2))
