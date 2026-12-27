"""Lands this handback in the shared files of the checkout it is run from the root of (once), then run
`make ui-schema`: python3 docs/checkpoints/town-junction/handback/apply.py"""
import json
import pathlib

HERE = pathlib.Path(__file__).parent


def edit(path, *pairs):
    p = pathlib.Path(path)
    s = p.read_text()
    for old, new in pairs:
        assert s.count(old) == 1, (path, old, s.count(old))
        s = s.replace(old, new)
    p.write_text(s)


edit("assets/kit/manifest.json",
     ('    { "id": "town_town_edge", "pack"',
      (HERE / "manifest-piece.json").read_text().rstrip("\n") + ',\n    { "id": "town_town_edge", "pack"'))
json.loads(pathlib.Path("assets/kit/manifest.json").read_text())
pathlib.Path("data/tiles/town_junction.ron").write_text((HERE / "town_junction.ron").read_text())
edit("crates/hex-core/src/catalog.rs",
     ('        include_str!("../../../data/tiles/town_street.ron"),\n    ),\n',
      '        include_str!("../../../data/tiles/town_street.ron"),\n    ),\n    (\n        "town_junction",\n'
      '        include_str!("../../../data/tiles/town_junction.ron"),\n    ),\n'))
edit("crates/hex-core/src/world.rs",
     ('                "town_street",\n            ]', '                "town_street",\n                "town_junction",\n            ]'))
edit("crates/hex-core/tests/data_validator.rs",
     ("const F1: [(&str, [SocketKind; 6]); 64]", "const F1: [(&str, [SocketKind; 6]); 65]"),
     ('    ("town_street", [Road, Grass, Grass, Road, Grass, Grass]),\n',
      '    ("town_street", [Road, Grass, Grass, Road, Grass, Grass]),\n'
      '    ("town_junction", [Road, Grass, Road, Grass, Road, Grass]),\n'),
     ('AWAITING_THUMBNAILS: &[&str] = &["town_street"]', 'AWAITING_THUMBNAILS: &[&str] = &["town_street", "town_junction"]'))
edit("crates/hex-app/src/thumbs.rs",
     ('            ("town_street", 6),\n', '            ("town_street", 6),\n            ("town_junction", 6),\n'),
     ("stages.len(), 64 + 321)", "stages.len(), 65 + 327)"))
edit("crates/hex-play/src/play.rs", ("tiles().len(), 64)", "tiles().len(), 65)"))
edit("web/ui/src/words.ts", ('  town_street: "Town street",\n', '  town_street: "Town street",\n  town_junction: "Town junction",\n'))
edit("web/ui/src/audio-mix.ts", ('"factory", "town_street"])', '"factory", "town_street", "town_junction"])'))
edit("web/ui/test/audio.test.ts",
     ('    town_street: "town",\n', '    town_street: "town",\n    town_junction: "town",\n'),
     ('    "town_street",\n', '    "town_street",\n    "town_junction",\n'))
g = pathlib.Path("crates/hex-play/tests/kit_gate.rs")
src = g.read_text()
assert "town_junction_pavement" not in src
g.write_text(src.rstrip("\n") + "\n" + (HERE / "kit_gate_town_junction.rs").read_text())
anchor = "/// A townsperson stops the walker, as a person, and leaves no trace once they have moved on.\n"
edit("crates/hex-play/src/walk/tests.rs", (anchor, (HERE / "walk_test.rs").read_text().lstrip("\n") + "\n" + anchor))
anchor = "    /// Blades grow on the desert's rim only, dry toward the sand, and none under an overlay: a tile\n"
edit("crates/hex-play/src/play/grass.rs", (anchor, (HERE / "grass_test.rs").read_text().lstrip("\n") + "\n" + anchor))
