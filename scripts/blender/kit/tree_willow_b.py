"""tree_willow_b: the swamp's smaller weeping willow, about 6 m tall, leaning and lopsided: its crown trails off behind
the lean in two low boughs (assets-source/refs/swamp_willow ref-1 right; owner WLR1, WLQ1 to WLQ4, all O1). A scatter
variant of tree_willow on its atlas, leaning along +x. Scripted, no Cycles bake: `_willow`.
make kit-build PIECE=tree_willow_b"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _willow as w


def floor(x: float, y: float) -> float:
    return 0.72 if x < 1.8 else 0.12


def tree() -> w.Tree:
    limbs = [
        # The leader, on up the lean, with its bare crook at the top.
        w.Limb([(0.92, 0.0, 2.2), (1.15, 0.05, 3.3), (1.5, 0.05, 4.4), (1.95, -0.05, 5.4), (2.5, -0.15, 5.8), (2.95, -0.2, 5.4)], (0.21, 0.035), 2.4, 13, longest=2.7),
        # The low arm over the water.
        w.Limb([(0.85, 0.05, 1.95), (1.5, 0.5, 2.9), (2.3, 0.8, 3.3), (3.0, 0.9, 2.9)], (0.17, 0.035), 0.15, 10, longest=3.5),
        # The two boughs that trail off behind.
        w.Limb([(0.9, -0.05, 2.2), (0.3, -0.35, 3.2), (-0.6, -0.65, 3.85), (-1.5, -0.8, 3.7), (-2.0, -0.85, 3.0)], (0.19, 0.035), 0.8, 13, longest=2.6),
        w.Limb([(0.95, 0.05, 2.3), (0.6, 0.6, 3.4), (0.0, 1.35, 4.2), (-0.6, 1.9, 4.0), (-0.9, 2.2, 3.4)], (0.17, 0.035), 1.0, 11, longest=2.6),
        w.Limb([(0.95, -0.1, 2.3), (1.1, -0.9, 3.4), (1.2, -1.8, 4.0), (1.25, -2.4, 3.4)], (0.16, 0.035), 0.9, 10, longest=2.6),
    ]
    for a in ((0, 0.55, 70, 1.2, 0.5, 0.5, 2.0, 7), (0, 0.50, -65, 1.3, 0.5, 0.5, 1.9, 7), (0, 0.35, 170, 1.3, 0.7, 0.4, 2.0, 7),
              (1, 0.55, -60, 1.1, 0.5, 0.4, 0.2, 5), (2, 0.50, 60, 1.1, 0.5, 0.4, 0.9, 6), (2, 0.55, -60, 1.1, 0.5, 0.4, 0.9, 6),
              (3, 0.55, 65, 1.0, 0.4, 0.4, 1.2, 5), (3, 0.50, -60, 1.2, 0.5, 0.4, 1.2, 6), (4, 0.55, 60, 1.0, 0.4, 0.4, 1.0, 5)):
        w.shoot(limbs, *a[:6], drop=a[6], cards=a[7], r=(0.06, 0.018), longest=2.5)
    return w.Tree(axis=[(0, 0, 0), (0.10, 0.0, 0.7), (0.42, 0.0, 1.4), (0.80, 0.0, 2.0), (1.0, 0.0, 2.45)], radius=(0.33, 0.25), flare=0.62,
                  roots=[(-70, 1.05, 0.16), (5, 1.05, 0.16), (75, 0.95, 0.15), (150, 1.25, 0.17), (222, 1.35, 0.18)],
                  limbs=limbs, bury=0.45, width=0.86, seed="tree_willow_b", far=(0.28, 2.4), arch=4, crown=w.Vector((0.7, 0.0, 2.9)))


if __name__ == "__main__":
    w.build("tree_willow_b", pathlib.Path(sys.argv[sys.argv.index("--") + 1]), __file__, tree(), floor, [(-0.1, 0.42), (0.8, 0.38), (1.6, 0.34)])
