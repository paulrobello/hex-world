"""Lands person_cap's shared-file entries in the checkout given as the argument (safe to run twice): the
manifest entry, the data/pieces.ron entry, the `town` pack, the 3,000 triangle person budget in budgets.py
and kit_gate.rs, and the person gate test.   python3 docs/checkpoints/townsfolk/handback/apply.py <root>"""
import pathlib
import sys

root = pathlib.Path(sys.argv[1]).resolve()
here = pathlib.Path(__file__).resolve().parent


def edit(path, *subs):
    p = root / path
    s = p.read_text()
    for mark, old, new in subs:
        if mark in s:
            print(f"{path}: has {mark!r}")
            continue
        assert s.count(old) == 1, (path, old, s.count(old))
        s = s.replace(old, new)
        print(f"{path}: added {mark!r}")
    p.write_text(s)


man = root / "assets/kit/manifest.json"
s = man.read_text()
if '"person_cap"' not in s:
    end = s.rstrip()
    assert end.endswith("} ] }"), end[-20:]
    man.write_text(end[:-len(" ] }")] + ",\n" + (here / "manifest-entry.json").read_text().rstrip() + " ] }\n")

r = root / "data/pieces.ron"
s = r.read_text()
if 'id: "person_cap"' not in s:
    i = s.index("\n    ],\n", s.index("    pieces: ["))
    r.write_text(s[:i] + "\n" + (here / "pieces-entry.ron").read_text().rstrip() + s[i:])

if '"town"' not in (root / "crates/hex-assets/src/kit_manifest.rs").read_text():
    edit("crates/hex-assets/src/kit_manifest.rs",
         ("PACKS: [&str; 10]", "PACKS: [&str; 9]", "PACKS: [&str; 10]"), ('"town"', '"swamp",\n];', '"swamp", "town",\n];'))
    edit("crates/hex-play/src/play/packs.rs", ('"town"', '                "swamp"\n', '                "swamp", "town"\n'))
edit("scripts/blender/lib/budgets.py",
     ("PERSON_LOD0_MAX", 'WATERFALL_LOD0_MAX = 4000\n', 'PERSON_LOD0_MAX = 3000\nWATERFALL_LOD0_MAX = 4000\n'),
     ('startswith("person_")', '    lod2 = LOD2_MAX_RATIO\n',
      '    if kind == "prop" and piece_id.startswith("person_"):\n        lod0 = PERSON_LOD0_MAX\n    lod2 = LOD2_MAX_RATIO\n'))
edit("crates/hex-play/tests/kit_gate.rs",
     ("const PERSON_LOD0_MAX", "/// The waterfall fall faces (rivers-at-levels spec §7, approved 2026-11-22: \"Fall",
      "/// Townspeople (`docs/kit/town-contract.md` People): seen from 1.5 m at eye height, so a tree's ceiling.\n"
      "const PERSON_LOD0_MAX: usize = 3_000;\n\n/// The waterfall fall faces (rivers-at-levels spec §7, approved 2026-11-22: \"Fall"),
     ('p.id.starts_with("person_") {', "    } else if p.kind == PieceKind::Prop && waterfall_drop(&p.id).is_some() {",
      '    } else if p.kind == PieceKind::Prop && p.id.starts_with("person_") {\n        PERSON_LOD0_MAX\n'
      "    } else if p.kind == PieceKind::Prop && waterfall_drop(&p.id).is_some() {"),
     ('value("PERSON_LOD0_MAX")', '    assert_eq!(\n        value("WATERFALL_LOD0_MAX")',
      '    assert_eq!(\n        value("PERSON_LOD0_MAX").parse::<usize>().unwrap(),\n        PERSON_LOD0_MAX\n    );\n'
      '    assert_eq!(\n        value("WATERFALL_LOD0_MAX")'),
     ('!id.starts_with("person_")', "            && waterfall_drop(id).is_none()\n        {",
      '            && !id.starts_with("person_")\n            && waterfall_drop(id).is_none()\n        {'),
     ("fn person_pieces_carry_motion_data_in_every_lod", "/// Farm animal motion contract (`hex_render::animal`",
      (here / "kit_gate_person.rs").read_text().rstrip() + "\n\n/// Farm animal motion contract (`hex_render::animal`"))
