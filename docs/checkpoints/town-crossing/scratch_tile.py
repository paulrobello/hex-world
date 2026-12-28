"""Scratch checkouts only, never landed: puts the crossing under the town street, for the engine's shots. Run from the
repo root after handback/apply.py."""
import pathlib

p = pathlib.Path("data/tiles/town_street.ron")
s = p.read_text()
assert s.count('Some("town_street_center")') == 1
p.write_text(s.replace('Some("town_street_center")', 'Some("town_crossing_center")'))
