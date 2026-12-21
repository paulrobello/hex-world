"""harbor: the P6 harbour works on beach_base (`_harbor`): quay, breakwater, slipway, steps, jetty,
bollards and rings, in the tile frame."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _harbor

_harbor.build_piece(__file__)
