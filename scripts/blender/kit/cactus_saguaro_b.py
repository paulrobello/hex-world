"""cactus_saguaro_b: a younger saguaro, 4.2 m, its two arms on neighbouring sides and close in height (the
narrower plants of assets-source/refs/desert ref-1). Scatter variant of cactus_saguaro on its atlas:
`_cactus`. make kit-build PIECE=cactus_saguaro_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _cactus

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_cactus.build_columnar(
    "cactus_saguaro_b", OUT, __file__, height=4.2, r=0.35, ribs=12, v_per_m=0.42, bury=0.25, trunk_rows=3,
    lean=-0.05, arms=(_cactus.Arm(z=1.45, reach=0.82, top=2.75, az=35.0, r=0.18),
                      _cactus.Arm(z=1.95, reach=0.78, top=3.45, az=160.0, r=0.165)))
