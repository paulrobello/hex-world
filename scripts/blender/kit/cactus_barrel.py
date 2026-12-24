"""cactus_barrel: the round barrel cactus of ref-3 (assets-source/refs/desert), 0.85 m, twenty ribs and a
ring of yellow flowers round its woolly crown. Runtime scatter prop, scripted, on cactus_saguaro's
atlas: `_cactus`. make kit-build PIECE=cactus_barrel"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _cactus

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

_cactus.build_barrel("cactus_barrel", OUT, __file__, height=0.80, r=0.46, ribs=20, v_per_m=0.62, bury=0.14,
                     flowers=11, flower=0.165)
