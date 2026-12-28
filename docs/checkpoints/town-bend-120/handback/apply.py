"""Lands this handback in the shared files of the checkout it is run from the root of (once). README.txt has the steps
that follow: python3 docs/checkpoints/town-bend-120/handback/apply.py
Counts are raised by one, not set, so it lands before or after town_bend_60's."""
import json
import pathlib
import re

HERE = pathlib.Path(__file__).parent
ID = "town_bend_120"


def edit(path, *pairs):
    p = pathlib.Path(path)
    s = p.read_text()
    for old, new in pairs:
        s, n = re.subn(old, new, s)
        assert n == 1, (path, old, n)
    p.write_text(s)


def after(line, new):
    """`new` below the one line that holds `line`."""
    return rf"(?m)^(.*{re.escape(line)}.*\n)", lambda m: m[1] + new


def more(pattern, *by):
    """The numbers in `pattern`'s odd groups raised."""
    return pattern, lambda m: "".join(str(int(g) + by[i // 2]) if i % 2 else g for i, g in enumerate(m.groups()))


def listed(m):
    """The quoted ids in group 2 with this tile's, in the test's sorted order."""
    return m[1] + ", ".join(f'"{x}"' for x in sorted({*re.findall(r'"(\w+)"', m[2]), ID})) + m[3]


piece = (HERE / "manifest-piece.json").read_text().rstrip("\n")
edit("assets/kit/manifest.json", (r'(    \{ "id": "town_town_edge", "pack")', lambda m: piece + ",\n" + m[1]))
json.loads(pathlib.Path("assets/kit/manifest.json").read_text())
pathlib.Path(f"data/tiles/{ID}.ron").write_text((HERE / f"{ID}.ron").read_text())
edit("crates/hex-core/src/catalog.rs",
     (r'(        include_str!\("../../../data/tiles/town_junction\.ron"\),\n    \),\n)',
      lambda m: m[1] + f'    (\n        "{ID}",\n        include_str!("../../../data/tiles/{ID}.ron"),\n    ),\n'))
edit("crates/hex-core/src/world.rs", after('"town_junction",', f'                "{ID}",\n'))
edit("crates/hex-core/tests/data_validator.rs",
     more(r"(const F1: \[\(&str, \[SocketKind; 6\]\); )(\d+)(\])", 1),
     after('("town_junction", [Road, Grass, Road', f'    ("{ID}", [Road, Grass, Road, Grass, Grass, Grass]),\n'),
     (r"(const AWAITING_THUMBNAILS: &\[&str\] = &\[)([^\]]*)\]",
      lambda m: m[1] + ", ".join([*filter(None, [m[2]]), f'"{ID}"']) + "]"))
edit("crates/hex-app/src/thumbs.rs", after('("town_junction", 6),', f'            ("{ID}", 6),\n'),
     more(r"(stages\.len\(\), )(\d+)( \+ )(\d+)(\))", 1, 6))
edit("crates/hex-play/src/play.rs", more(r"(tiles\(\)\.len\(\), )(\d+)(\))", 1))
edit("web/ui/src/words.ts", after('  town_junction: "Town junction",', f'  {ID}: "Town wide bend",\n'))
edit("web/ui/src/audio-mix.ts", (r'(const TOWN_TILES = new Set\(\[[^\]]*"town_junction")', lambda m: m[1] + f', "{ID}"'),
     (r'(?m)^(  "town_junction",\n)', lambda m: m[1] + f'  "{ID}",\n'))
edit("web/ui/test/audio.test.ts", after('    town_junction: "town",', f'    {ID}: "town",\n'),
     (r'(?m)^(    "town_junction",\n)', lambda m: m[1] + f'    "{ID}",\n'),
     (r'(const where = \[)([^\]]*"town_junction"[^\]]*)(\])', listed),
     (r'(schema\.catalog\.tiles\)\]\.sort\(\), \[)([^\]]*"town_junction"[^\]]*)(\])', listed))
for path, name in (("crates/hex-play/tests/kit_gate.rs", "kit_gate_town_bend_120.rs"),
                   ("crates/hex-play/src/walk/tests.rs", "walk_test.rs")):
    p = pathlib.Path(path)
    test = (HERE / name).read_text()
    assert test.split("\nfn ")[1].split("(")[0] not in p.read_text()
    p.write_text(p.read_text().rstrip("\n") + "\n" + test)
