"""Scratch checkouts only, never landed: stands two beacons on the town street at the crossing contract's places, for
the shots. Run from the repo root after handback/apply.py."""
import pathlib

p = pathlib.Path("data/tiles/town_street.ron")
s = p.read_text()
key = '            (piece: "town_lamp", at: (-6.4, -3.62)'
assert s.count(key) == 1 and "town_beacon" not in s
p.write_text(s.replace(key, '            (piece: "town_beacon", at: (-2.65, 3.62), y: 0.2, yaw_deg: 270.0),\n'
                            '            (piece: "town_beacon", at: (2.65, -3.62), y: 0.2, yaw_deg: 90.0),\n' + key))
