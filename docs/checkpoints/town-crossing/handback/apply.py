"""Lands this handback in the shared files of the checkout it is run from the root of (once):
python3 docs/checkpoints/town-crossing/handback/apply.py"""
import json
import pathlib
import re

HERE = pathlib.Path(__file__).parent
m = pathlib.Path("assets/kit/manifest.json")
s = m.read_text()
assert "town_crossing_center" not in s
piece = (HERE / "manifest-piece.json").read_text().rstrip("\n")
s, n = re.subn(r'(    \{ "id": "town_town_edge", "pack")', lambda x: piece + ",\n" + x[1], s)
assert n == 1, n
json.loads(s)
m.write_text(s)
g = pathlib.Path("crates/hex-play/tests/kit_gate.rs")
src = g.read_text()
assert "town_crossing_follows" not in src
g.write_text(src.rstrip("\n") + "\n" + (HERE / "kit_gate_town_crossing.rs").read_text())
