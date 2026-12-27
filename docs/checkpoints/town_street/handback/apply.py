"""Lands this handback in the shared files of the checkout it is run from the root of (once):
python3 docs/checkpoints/town_street/handback/apply.py"""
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


# assets/kit/manifest.json is hand-formatted: insert text.
mats = (HERE / "manifest-materials.json").read_text().strip().strip("{}").strip()
pieces = (HERE / "manifest-pieces.json").read_text().strip().strip("[]").strip("\n").rstrip()
m = pathlib.Path("assets/kit/manifest.json")
s = m.read_text()
at = s.index('"peat": {')
end = s.index("\n", at)
line = s[at:end]
assert line.endswith("} } },"), line[-20:]
s = s[:at] + line[:-3].rstrip() + ",\n    " + mats + " }," + s[end:]
assert s.rstrip().endswith("} } ] }"), s[-40:]
s = s.rstrip()[: -len(" ] }")] + ",\n" + pieces + " ] }\n"
json.loads(s)
m.write_text(s)

edit("data/pieces.ron", ("    ],\n    parts: [", (HERE / "pieces-town_lamp.ron").read_text() + "    ],\n    parts: ["))
edit("crates/hex-assets/src/kit_manifest.rs",
     ("PACKS: [&str; 9]", "PACKS: [&str; 10]"),
     ('    CORE_PACK, "props", "forest", "hero", "village", "water", "desert", "tundra", "swamp",\n',
      '    CORE_PACK, "props", "forest", "hero", "village", "water", "desert", "tundra", "swamp", "town",\n'))
edit("crates/hex-play/src/play/packs.rs",
     ('                "swamp"\n            ]', '                "swamp", "town"\n            ]'))
edit("crates/hex-core/src/piece.rs",
     ("    BufferStop,\n    Boat,", "    BufferStop,\n    Lamp,\n    Boat,"),
     ('            PropLabel::BufferStop => "buffer_stop",\n',
      '            PropLabel::BufferStop => "buffer_stop",\n            PropLabel::Lamp => "lamp",\n'))
edit("crates/hex-play/src/walk/tests.rs",
     ('        ("rail_buffer_stop", "buffer_stop"),\n',
      '        ("rail_buffer_stop", "buffer_stop"),\n        ("town_lamp", "lamp"),\n'))
edit("web/ui/src/bridge.ts", ('  | "buffer_stop"\n', '  | "buffer_stop"\n  | "lamp"\n'))
edit("docs/agent-operability.md", ("`buffer_stop`, `boat`, `stage`, `well`, `rock` or `waterfall`, else `null`), `agents_paused`",
                                   "`buffer_stop`, `lamp`, `boat`, `stage`, `well`, `rock` or `waterfall`, else `null`), `agents_paused`"))
g = pathlib.Path("crates/hex-play/tests/kit_gate.rs")
src = g.read_text()
assert "town_pavement_is_whole" not in src
g.write_text(src.rstrip("\n") + "\n" + (HERE / "kit_gate_town.rs").read_text())
