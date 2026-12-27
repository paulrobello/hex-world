# town_shop friction log

1. **An open end on a sill showed the meadow through the building.** The kit draws front faces only, and Blender stills hid it; the first in-engine close-up showed a green chip in the door recess. Fix: a closed block, and `docs/checkpoints/town-buildings/holes.py`, which casts 200,000 rays per LOD and reports first hits on the back of a face. It then found open chimney-pot rims, pipe backs, and LOD2 roofs without soffits. Skill: proposed for gates.md or the lib, "Run a back-face ray sweep on every LOD before the bake".
2. **Wall openings.** The sashes stand 6 cm back in real openings. The wall is cut on one grid per face, so there is no T-junction beside an opening.
3. **ref-1 shows the shop's roof two ways** (eaves to the street in the back row, a gable to the rear in the front row). The street view was followed: ridge along the road.
