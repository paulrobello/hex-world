"""town_bend_60_center: road_bend_60_center's road, the sharp bend between edges 0 and 1, with a stone pavement on both
sides and paved forecourts to the three buildings outside the turn. Contract, paving and builder: _town_bend_sharp.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _town_bend_sharp

# LOD1 (the paving's joints) sets LOD0's floor; the road keeps road_bend_60_center's segments.
_town_bend_sharp.build("town_bend_60_center", __file__, 1760, (24, 11, 3))
