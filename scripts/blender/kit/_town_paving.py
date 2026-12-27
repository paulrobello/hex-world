"""The stone layout the paving set (`mat_paving.py`) and the pieces that lay it (`_town_street.py`) share.

TILE_M divides the pitch between two tiles (2 * APOTHEM) into 7, so the pattern comes round at every
hex border, where a joint crosses the whole pavement."""
from lib import hexgeo

TILES_PER_PITCH = 7
TILE_M = 2.0 * hexgeo.APOTHEM / TILES_PER_PITCH
FLAG_W, EDGING_W = 1.90, 0.15  # across the pavement: the flags, then the outer edging
assert 2 * FLAG_W + EDGING_W <= TILE_M

# Two strips of flags, each two half tiles long: (rank width, its flag lengths from kerb to edging) in
# proportion; `ranks` scales them to fill the half tile and FLAG_W.
STRIPS = (
    (((0.70, (0.62, 0.86, 0.42)), (0.60, (0.40, 0.72, 0.78)), (0.68, (0.84, 0.50, 0.56))),
     ((0.58, (0.56, 0.40, 0.94)), (0.74, (0.92, 0.98)), (0.66, (0.46, 0.80, 0.64)))),
    (((0.66, (0.78, 0.44, 0.68)), (0.72, (0.52, 0.88, 0.50)), (0.60, (0.98, 0.92))),
     ((0.62, (0.44, 0.60, 0.86)), (0.56, (0.74, 0.58, 0.58)), (0.80, (0.50, 0.96, 0.44)))),
)
EDGING = ((0.62, 0.72, 0.64), (0.95, 1.03))


def _halves(widths_of):
    """(start, width) of every item of two half tiles, each half scaled to TILE_M / 2."""
    for h, widths in enumerate(widths_of):
        u, k = h * TILE_M / 2, TILE_M / 2 / sum(widths)
        for w in widths:
            yield u, w * k
            u += w * k


def ranks(strip):
    """[(u start, width, flag lengths)] of a strip's six ranks, in metres."""
    spans = _halves([[w for w, _ in half] for half in STRIPS[strip]])
    lengths = [f for half in STRIPS[strip] for _, f in half]
    return [(u, w, [x * FLAG_W / sum(f) for x in f]) for (u, w), f in zip(spans, lengths)]


def flag_stones():
    out = []
    for strip in (0, 1):
        for u, w, lengths in ranks(strip):
            v = strip * FLAG_W
            for n in lengths:
                out.append((u, u + w, v, v + n, False))
                v += n
    return out


def edging_stones():
    return [(u, u + w, 2 * FLAG_W, TILE_M, True) for u, w in _halves(EDGING)]
