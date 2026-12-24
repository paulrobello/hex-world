"""cactus_prickly: the prickly pear of ref-3 (assets-source/refs/desert), 1 m, eleven flat oval pads.
Runtime scatter prop, scripted, on cactus_saguaro's atlas: `_cactus`. make kit-build PIECE=cactus_prickly"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _cactus

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
from _cactus import Pad

PADS = [
    Pad(None, 0, -7, 6, 8, 0.45, 0.30), Pad(None, 0, 22, -8, -28, 0.43, 0.28),
    Pad(0, -48, -28, 10, 14, 0.39, 0.33), Pad(0, 26, 7, -12, 24, 0.29, 0.20),
    Pad(1, 14, 22, 10, -12, 0.38, 0.29), Pad(1, -30, -4, 26, 62, 0.29, 0.19),
    Pad(2, 14, 4, -4, 10, 0.40, 0.27), Pad(2, -62, -74, 6, 18, 0.27, 0.20),
    Pad(4, -16, -6, 8, 4, 0.25, 0.165), Pad(4, 46, 48, -10, -22, 0.24, 0.17),
    Pad(5, 4, -6, 14, 26, 0.26, 0.165),
]
_cactus.build_prickly("cactus_prickly", OUT, __file__, pads=PADS, thick=0.05, collider_r=0.3, collider_h=0.6,
                      roots=[(-0.03, 0.0, -0.09), (0.045, 0.045, -0.1)])
