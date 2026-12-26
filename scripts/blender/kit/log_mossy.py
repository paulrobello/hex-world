"""log_mossy: the swamp's fallen log, half covered in moss, with shelf fungi and hollow broken ends, about 3.5 m
long (assets-source/refs/swamp ref-3). Runtime scatter prop on dead_tree's atlas: `_deadwood`.
make kit-build PIECE=log_mossy"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _deadwood as dw

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

dw.log("log_mossy", OUT, __file__, half=1.60, radius=(0.345, 0.285), bury=0.16, bend=0.06, turn=14,
       ends=([(0.0, 0.04), (0.10, 0.18), (0.15, -0.10), (0.25, 0.12), (0.35, 0.20), (0.40, -0.14), (0.50, 0.10), (0.60, 0.16), (0.65, -0.12), (0.75, 0.17), (0.85, -0.08), (0.90, 0.12)],
             [(0.0, 0.10), (0.10, -0.10), (0.20, 0.16), (0.30, 0.12), (0.35, -0.14), (0.45, 0.14), (0.55, 0.20), (0.60, -0.08), (0.70, 0.14), (0.80, 0.04), (0.85, -0.12), (0.95, 0.12)]),
       hollows=(0.55, 0.18), stubs=[(0.72, 78, 0.20, 0.060)],
       fungi=[dw.Fungus(0.66, 150, 0.15), dw.Fungus(0.44, 170, 0.14), dw.Fungus(-0.74, 164, 0.14), dw.Fungus(-0.30, 22, 0.14)])
