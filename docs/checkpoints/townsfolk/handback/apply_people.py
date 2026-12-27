"""Lands the five townspeople after person_cap in the checkout given as the argument (safe to run twice): the
manifest and data/pieces.ron entries, their `RIGS` rows with the bake report test, and `folk::PIECES`.
Run `cargo fmt` afterwards.   python3 docs/checkpoints/townsfolk/handback/apply_people.py <root>"""
import pathlib
import sys

IDS = ["person_scarf", "person_overcoat", "person_cardigan", "person_apron", "person_dungarees"]
root = pathlib.Path(sys.argv[1]).resolve()
here = pathlib.Path(__file__).resolve().parent


def land(path, *subs):
    p = root / path
    s = p.read_text()
    if IDS[0] in s:
        print(f"{path}: already has the people")
        return
    for old, new in subs:
        assert s.count(old) == 1, (path, old, s.count(old))
        s = s.replace(old, new)
    p.write_text(s)
    print(f"{path}: added {len(IDS)} people")


man = root / "assets/kit/manifest.json"
s = man.read_text()
if IDS[0] not in s:
    end = s.rstrip()
    assert end.endswith("} ] }"), end[-20:]
    man.write_text(end[:-len(" ] }")] + ",\n" + (here / "manifest-entries.json").read_text().rstrip() + " ] }\n")
r = root / "data/pieces.ron"
s = r.read_text()
if IDS[0] not in s:
    i = s.index("\n    ],\n", s.index("    pieces: ["))
    r.write_text(s[:i] + "\n" + (here / "pieces-entries.ron").read_text().rstrip() + s[i:])

report = '(\n            "{0}",\n            include_str!("../../../assets-source/kit/{0}/bake-report.json"),\n        )'
land("crates/hex-render/src/person.rs",
     ("        swing: 0.35,\n    },\n)];\n", "        swing: 0.35,\n    },\n),\n" + (here / "rigs-rows.rs").read_text() + "];\n"),
     (report.format("person_cap") + "];", ", ".join(report.format(i) for i in ["person_cap", *IDS]) + "];"))
land("crates/hex-play/src/folk.rs",
     ('&["person_cap"]', "&[" + ", ".join(f'"{i}"' for i in ["person_cap", *IDS]) + "]"))
