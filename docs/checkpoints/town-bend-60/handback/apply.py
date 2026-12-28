"""Lands this handback in the shared files of the checkout it is run from the root of (once), then run
`make ui-schema`: python3 docs/checkpoints/town-bend-60/handback/apply.py

Anchors sit beside the town junction's lines and counts are raised by this tile's share, so it lands before or after
the wide bend's."""
import json
import pathlib
import re

HERE = pathlib.Path(__file__).parent


def edit(path, *pairs):
    p = pathlib.Path(path)
    s = p.read_text()
    for old, new in pairs:
        assert s.count(old) == 1, (path, old, s.count(old))
        s = s.replace(old, new)
    p.write_text(s)


def raise_count(path, pattern, *by):
    """Adds `by` to the numbers `pattern` captures, in its one place."""
    p = pathlib.Path(path)
    s = p.read_text()
    found = list(re.finditer(pattern, s))
    assert len(found) == 1, (path, pattern, len(found))
    m = found[0]
    for g in range(len(by), 0, -1):
        s = s[:m.start(g)] + str(int(m[g]) + by[g - 1]) + s[m.end(g):]
    p.write_text(s)


assert not pathlib.Path("data/tiles/town_bend_60.ron").exists(), "already landed"
edit("assets/kit/manifest.json",
     ('    { "id": "town_town_edge", "pack"',
      (HERE / "manifest-piece.json").read_text().rstrip("\n") + ',\n    { "id": "town_town_edge", "pack"'))
json.loads(pathlib.Path("assets/kit/manifest.json").read_text())
pathlib.Path("data/tiles/town_bend_60.ron").write_text((HERE / "town_bend_60.ron").read_text())
edit("crates/hex-core/src/catalog.rs",
     ('        include_str!("../../../data/tiles/town_junction.ron"),\n    ),\n',
      '        include_str!("../../../data/tiles/town_junction.ron"),\n    ),\n    (\n        "town_bend_60",\n'
      '        include_str!("../../../data/tiles/town_bend_60.ron"),\n    ),\n'))
edit("crates/hex-core/src/world.rs",
     ('                "town_junction",\n', '                "town_junction",\n                "town_bend_60",\n'))
# A tile with its own edge pieces got no pair piece at all, so this one would never carry its pavements over a seam.
edit("crates/hex-core/src/world.rs",
     ("/// flags say whether the local edges either side carry the same pair. A tile that lists its edge\n"
      "/// pieces explicitly gets none, and so does a ring cell.\n",
      "/// flags say whether the local edges either side carry the same pair. A tile that lists its edge\n"
      "/// pieces explicitly gets them on its paved edges only (the pavements lie beside the road's own\n"
      "/// piece), and a ring cell gets none.\n"),
     ("    if def.edge_pieces != EdgePieces::Derived {\n        return Default::default();\n    }\n"
      "    let sockets = catalog.sockets();\n",
      "    let explicit = def.edge_pieces != EdgePieces::Derived;\n    let sockets = catalog.sockets();\n"),
     ("        let e = e as u8;\n        let (own, neighbour) = pair(e)?;\n",
      "        if explicit && !def.edges[e].pavement {\n            return None;\n        }\n"
      "        let e = e as u8;\n        let (own, neighbour) = pair(e)?;\n"),
     ("    /// A forest beside a massif's ring cells reads the massif's outer socket there, as\n",
      (HERE / "pair_test.rs").read_text() + "    /// A forest beside a massif's ring cells reads the massif's outer socket there, as\n"))
raise_count("crates/hex-core/tests/data_validator.rs", r"const F1: \[\(&str, \[SocketKind; 6\]\); (\d+)\]", 1)
edit("crates/hex-core/tests/data_validator.rs",
     ('    ("town_junction", [Road, Grass, Road, Grass, Road, Grass]),\n',
      '    ("town_junction", [Road, Grass, Road, Grass, Road, Grass]),\n'
      '    ("town_bend_60", [Road, Road, Grass, Grass, Grass, Grass]),\n'))
p = pathlib.Path("crates/hex-core/tests/data_validator.rs")
s, n = re.subn(r"(AWAITING_THUMBNAILS: &\[&str\] = &\[)([^\]]*)\]",
               lambda m: m[1] + ", ".join(filter(None, [m[2], '"town_bend_60"'])) + "]", p.read_text())
assert n == 1
p.write_text(s)
edit("crates/hex-app/src/thumbs.rs",
     ('            ("town_junction", 6),\n', '            ("town_junction", 6),\n            ("town_bend_60", 6),\n'))
raise_count("crates/hex-app/src/thumbs.rs", r"stages\.len\(\), (\d+) \+ (\d+)\)", 1, 6)
raise_count("crates/hex-play/src/play.rs", r"tiles\(\)\.len\(\), (\d+)\)", 1)
edit("web/ui/src/words.ts",
     ('  town_junction: "Town junction",\n', '  town_junction: "Town junction",\n  town_bend_60: "Town bend 60°",\n'))
edit("web/ui/src/audio-mix.ts", ('"town_street", "town_junction"', '"town_street", "town_junction", "town_bend_60"'))
edit("web/ui/test/audio.test.ts",
     ('    town_junction: "town",\n', '    town_junction: "town",\n    town_bend_60: "town",\n'),
     ('    "town_junction",\n', '    "town_junction",\n    "town_bend_60",\n'))
g = pathlib.Path("crates/hex-play/tests/kit_gate.rs")
g.write_text(g.read_text().rstrip("\n") + "\n" + (HERE / "kit_gate_town_bend_60.rs").read_text())
anchor = "/// A townsperson stops the walker, as a person, and leaves no trace once they have moved on.\n"
edit("crates/hex-play/src/walk/tests.rs", (anchor, (HERE / "walk_test.rs").read_text().lstrip("\n") + "\n" + anchor))
