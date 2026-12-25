"""Lands the tundra props' entries in a checkout: the manifest, data/pieces.ron, the kit scenario block, the
`tundra` pack (skipped when the ground already added it) and the walk label rows. Each edit asserts its
anchor, so a moved anchor stops the script instead of landing half an entry; a second run changes nothing.
Anchors match main at 349f9d6. `tundra_base_moss` in pieces.ron is a placeholder for the ground's moss
slot: pass the real name. The props stand on forest_base until `--ground` names the tundra's base, and
their heights in the block (`TUNDRA_PROPS`) are forest_base's relief: refit them to the new ground.
What the props need from the ground's scatter rules, not applied here: the most the ground may slope under each
(`docs/checkpoints/tundra-props/slope.py`: large boulder 0.42, small boulder 0.62, scree 0.45, cushion 0.54)
and a border that keeps them off the grass rim, as `SAND_BORDER` does for the desert. A `level_within` row is
needed only where the ground is steeper than that under a whole footprint.
`kit_layout_is_the_pinned_vector` prints the new length and hash to pin after the block lands.
Usage (repo root): python3 docs/checkpoints/tundra-props/handback/apply.py [--moss <slot>] [--ground <base piece>]"""
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent


def opt(name: str, default: str) -> str:
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def edit(path: str, done: str, *pairs: tuple[str, str]) -> None:
    p = pathlib.Path(path)
    s = p.read_text()
    if done in s:
        print(f"{path}: already applied")
        return
    for old, new in pairs:
        assert s.count(old) == 1, f"{path}: anchor found {s.count(old)} times: {old!r}"
        s = s.replace(old, new)
    p.write_text(s)
    print(f"{path}: applied")


manifest = (HERE / "manifest.txt").read_text().rstrip("\n")
m = pathlib.Path("assets/kit/manifest.json")
s = m.read_text()
if "boulder_frost_large" not in s:
    assert s.endswith(" } ] }\n"), "manifest tail"
    m.write_text(s[:-len(" ] }\n")] + ",\n" + manifest + " ] }\n")
json.loads(m.read_text())
pieces = (HERE / "pieces.ron.txt").read_text().replace("tundra_base_moss", opt("--moss", "tundra_base_moss"))
edit("data/pieces.ron", "boulder_frost_large", ("    ],\n    parts: [\n", pieces + "    ],\n    parts: [\n"))
block = (HERE / "kit_scene.rs.txt").read_text().replace('"forest_base"', f'"{opt("--ground", "forest_base")}"')
edit("crates/hex-render/src/kit_scene.rs", "block_tundra_props",
     ("    block_desert_props(&mut v);\n", "    block_desert_props(&mut v);\n    block_tundra_props(&mut v);\n"),
     ("fn block_waterfalls(v: &mut Vec<Placement>) {\n", block + "fn block_waterfalls(v: &mut Vec<Placement>) {\n"))
edit("crates/hex-assets/src/kit_manifest.rs", '"tundra"',
     ('pub const PACKS: [&str; 7] = [\n    CORE_PACK, "props", "forest", "hero", "village", "water", "desert",\n];',
      'pub const PACKS: [&str; 8] = [\n    CORE_PACK, "props", "forest", "hero", "village", "water", "desert", "tundra",\n];'))
edit("crates/hex-play/src/play/packs.rs", '"tundra"',
     ('CORE_PACK, "props", "forest", "hero", "village", "water", "desert"\n',
      'CORE_PACK, "props", "forest", "hero", "village", "water", "desert", "tundra"\n'))
edit("crates/hex-play/src/walk/tests.rs", '"boulder_frost',
     ('        ("sandstone_*", "rock"),\n',
      '        ("sandstone_*", "rock"),\n        ("boulder_frost*", "rock"),\n        ("scree_*", "rock"),\n'
      '        ("birch_*", "tree"),\n'),
     ('            || piece.starts_with("sandstone_")\n',
      '            || piece.starts_with("sandstone_")\n            || piece.starts_with("boulder_frost")\n'
      '            || piece.starts_with("scree_")\n'))
