"""Writes scatter-mixed-farms.json (run from the repo root: python3 docs/checkpoints/scatter/make_mixed_farms.py).

The mixed scatter world (scatter-mixed.json: rivers, beaches, ocean and the land scatter tiles,
every scatter piece drawing) with two farms on its free grass cells, so one overview holds the
water, coast and farm scatter with B1's boulders, B2's walls and hedges and B3's water props
(owner A34 Q3, shared-scatter card criterion 2). `make shots-scatter` gates its every-tile overview
at 500 draws (check.mjs). Re-run after scatter-mixed.json changes so both worlds stay in step.
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
# The cells B2 picked (docs/checkpoints/walls-hedges/make_scripts.py): the cells beside the mixed
# world's roads and coast refuse field tiles, whose lanes and shores face them.
FARMS = [(0, 1), (-1, 2)]

cmds = json.loads((HERE / "scatter-mixed.json").read_text())
at = next(i for i, c in enumerate(cmds) if c["cmd"] == "toggle" and c.get("what") == "photo")
assert cmds[at - 1] == {"cmd": "hover", "q": 9, "r": -9}, cmds[at - 1]
farms = [x for q, r in FARMS for x in ({"cmd": "select_tile", "id": "farm"}, {"cmd": "hover", "q": q, "r": r},
                                       {"cmd": "place", "q": q, "r": r})]
out = cmds[: at - 1] + farms + cmds[at - 1:]
# Only the every-tile overview: dump and still, then exit.
end = next(i for i, c in enumerate(out) if c["cmd"] == "screenshot")
out = out[: end + 1] + [{"cmd": "exit"}]
names = {"scatter-mixed-world": "scatter-mixed-farms-world", "scatter-15-mixed-overview": "scatter-16-mixed-farms-overview"}
for c in out:
    if c["cmd"] in ("dump_state", "screenshot"):
        c["name"] = names[c["name"]]
(HERE / "scatter-mixed-farms.json").write_text(json.dumps(out) + "\n")
print("wrote", HERE / "scatter-mixed-farms.json")
