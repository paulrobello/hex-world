"""cactus_saguaro: the tall saguaro of ref-3 (assets-source/refs/desert), 5 m, twelve deep ribs and two
upturned arms at different heights. Runtime scatter prop, scripted, no Cycles bake: `_cactus`. It owns
the cactus atlas the other three borrow. make kit-build PIECE=cactus_saguaro"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _cactus

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_cactus.build_columnar(
    "cactus_saguaro", OUT, __file__, height=5.0, r=0.40, ribs=12, v_per_m=0.375, bury=0.25, trunk_rows=3,
    arms=(_cactus.Arm(z=2.25, reach=1.02, top=3.85, az=8.0, r=0.205),
          _cactus.Arm(z=1.6, reach=1.0, top=3.3, az=196.0, r=0.195)))
