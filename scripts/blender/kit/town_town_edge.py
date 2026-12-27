"""town_town_edge: carries both pavements from their rounded ends to the border, where two town streets meet.
Authored for edge 0 and turned 180 degrees for edge 3. Contract, paving and builder: _town_street.py."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _town_street

_town_street.build_edge("town_town_edge", __file__, (180, 60, 0))
