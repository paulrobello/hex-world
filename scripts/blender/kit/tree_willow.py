"""tree_willow: the swamp's old broad weeping willow, about 9 m tall (assets-source/refs/swamp_willow ref-1 left,
ref-2; owner WLR1, WLQ1 to WLQ4, all O1). It leans along +x, where its lowest curtains trail just over the water of the
pool it stands beside. Runtime scatter prop, scripted, no Cycles bake: `_willow`. It owns the willows' atlas.
make kit-build PIECE=tree_willow"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _willow as w


def floor(x: float, y: float) -> float:
    """How low a curtain may hang (m over the trunk's foot), the same in `scatter::LEANING`: near the water where the
    pool lies, higher over its far bank, and over a mound elsewhere."""
    return 0.72 if x < 2.4 else 0.08 if x < 5.6 else 0.40


def tree() -> w.Tree:
    limbs = [
        # The two low arms on the lean side, whose curtains reach the water.
        w.Limb([(1.05, 0.05, 2.35), (2.3, 0.55, 3.65), (3.5, 1.0, 4.2), (4.5, 1.25, 4.0), (5.1, 1.3, 3.3)], (0.31, 0.05), 0.1, 15, along=0.35, longest=4.1),
        w.Limb([(1.0, -0.1, 2.25), (1.9, -1.1, 3.4), (2.9, -2.1, 4.1), (3.8, -2.8, 4.0), (4.3, -3.1, 3.3)], (0.28, 0.05), 0.1, 13, along=0.35, longest=4.1),
        # The leaders: one up the lean, one over the trunk.
        w.Limb([(1.3, 0.05, 2.8), (1.75, -0.05, 4.6), (2.1, -0.3, 6.2), (2.5, -0.6, 7.4), (3.1, -0.9, 7.8), (3.7, -1.1, 7.2)], (0.30, 0.045), 3.4, 15, along=0.40, longest=3.9),
        w.Limb([(1.2, 0.1, 2.8), (1.15, 0.5, 4.6), (1.05, 0.9, 6.5), (0.85, 1.1, 8.0), (0.3, 1.2, 8.6), (-0.4, 1.25, 8.0)], (0.27, 0.045), 3.8, 17, along=0.42, longest=4.0),
        # Three arms away from the lean, higher and shorter.
        w.Limb([(1.0, -0.05, 2.7), (0.1, -0.35, 4.3), (-0.9, -0.75, 5.6), (-2.0, -1.05, 5.8), (-2.7, -1.2, 4.9)], (0.25, 0.045), 1.2, 13, along=0.35, longest=3.7),
        w.Limb([(1.1, 0.15, 2.6), (0.95, 1.3, 4.2), (0.8, 2.5, 5.4), (0.75, 3.5, 5.4), (0.7, 4.1, 4.5)], (0.24, 0.045), 1.2, 13, along=0.35, longest=3.7),
        w.Limb([(1.2, -0.15, 2.7), (1.05, -1.2, 4.6), (0.75, -2.3, 6.0), (0.5, -3.3, 6.0), (0.4, -3.9, 5.1)], (0.24, 0.045), 1.6, 13, along=0.35, longest=3.7),
    ]
    #        parent t  turn  out  rise fall
    for a in ((0, 0.45, 55, 1.5, 0.65, 0.5, 0.9, 6), (1, 0.55, -50, 1.2, 0.6, 0.5, 0.8, 5), (2, 0.55, 75, 1.6, 0.6, 0.9, 3.0, 6),
              (2, 0.45, -80, 1.8, 0.6, 0.9, 2.6, 6), (2, 0.38, 5, 2.2, 0.8, 1.0, 2.2, 6), (3, 0.60, 85, 1.4, 0.6, 0.9, 3.4, 6),
              (3, 0.62, -90, 1.6, 0.6, 0.9, 3.4, 6), (3, 0.45, 20, 1.9, 0.8, 0.9, 2.8, 6), (4, 0.5, 65, 1.5, 0.7, 0.7, 1.3, 5),
              (4, 0.5, -60, 1.6, 0.6, 0.7, 1.3, 5), (5, 0.55, -65, 1.6, 0.6, 0.7, 1.1, 5), (6, 0.5, 65, 1.6, 0.6, 0.7, 1.8, 5)):
        w.shoot(limbs, *a[:6], drop=a[6], cards=a[7], longest=4.0 if a[6] < 0.5 else 3.3)
    return w.Tree(axis=[(0, 0, 0), (0.10, 0.0, 0.8), (0.42, 0.02, 1.6), (0.88, 0.02, 2.4), (1.25, 0.0, 3.0)], radius=(0.60, 0.50), flare=1.05,
                  roots=[(-74, 1.75, 0.27), (-4, 1.70, 0.28), (62, 1.60, 0.25), (138, 1.95, 0.28), (208, 2.25, 0.31)],
                  limbs=limbs, bury=0.55, width=0.98, seed="tree_willow", crown=w.Vector((1.3, 0.0, 4.4)))


if __name__ == "__main__":
    w.build("tree_willow", pathlib.Path(sys.argv[sys.argv.index("--") + 1]), __file__, tree(), floor, [(-0.1, 0.72), (0.8, 0.66), (1.6, 0.58)])
