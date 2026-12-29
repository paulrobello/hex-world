"""river_stones_c: four bank stones in a loose cluster, a riverbank scatter prop (owner, 2026-10-26: rocks and reeds are scatter,
not baked into the tile). Refs: assets-source/refs/river. Scripted route, prop kind (LOD0 <=
1,500 tris): make kit-build PIECE=river_stones_c. Pipeline: `_river_stones`. The seeded plan stood its two
biggest stones in one another, so LAYOUT places the four (owner STQ1 O1, 2026-12-28): 2 cm or more apart,
within the 1.3 m footprint, and the low ones near the pivot's contour, or the bank would bury them."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import _river_stones

# (x, y, further turn) of each stone, biggest first
LAYOUT = ((0.789, 0.020, 1.09), (-0.385, 0.058, -0.03), (-0.956, -0.112, -0.04), (0.178, -0.025, 0.36))

_river_stones.build("river_stones_c", __file__, 4, LAYOUT)
