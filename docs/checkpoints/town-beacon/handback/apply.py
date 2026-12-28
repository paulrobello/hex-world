"""Lands town_beacon in the shared files of the checkout it is run from the root of (once):
python3 docs/checkpoints/town-beacon/handback/apply.py
Label: PropLabel::Lamp ("lamp"), which exists, so no Rust enum or TypeScript changes and no `make ui-schema`."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent


def edit(path, old, new):
    p = pathlib.Path(path)
    s = p.read_text()
    assert s.count(old) == 1, (path, old, s.count(old))
    p.write_text(s.replace(old, new))


# assets/kit/manifest.json is hand-formatted: insert text.
m = pathlib.Path("assets/kit/manifest.json")
s = m.read_text().rstrip()
assert '"town_beacon"' not in s and s.endswith("] }"), s[-40:]
s = s[:-len("] }")].rstrip() + ",\n" + (HERE / "manifest-piece.json").read_text().rstrip() + " ] }\n"
json.loads(s)
m.write_text(s)
edit("data/pieces.ron", "    ],\n    parts: [", (HERE / "pieces-town_beacon.ron").read_text() + "    ],\n    parts: [")
edit("crates/hex-play/src/walk/tests.rs", '        ("town_lamp", "lamp"),\n',
     '        ("town_lamp", "lamp"),\n        ("town_beacon", "lamp"),\n')
