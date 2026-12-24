"""Lands the desert props' entries in a checkout: the manifest, data/pieces.ron, the kit scenario block,
the `desert` pack, the evergreen rule and the walk label rows. Each edit asserts its anchor, so a moved
anchor stops the script instead of landing half an entry; a second run changes nothing.
`desert_base_sand` in pieces.ron is a placeholder for the ground's sand slot: pass the real name.
`kit_layout_is_the_pinned_vector` prints the new length and hash to pin after the block lands.
Usage (repo root): python3 docs/checkpoints/desert-props/handback/apply.py [--sand <slot>] [--ground <base piece>]"""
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
if "cactus_saguaro" not in s:
    assert s.endswith(" } ] }\n"), "manifest tail"
    m.write_text(s[:-len(" ] }\n")] + ",\n" + manifest + " ] }\n")
json.loads(m.read_text())
pieces = (HERE / "pieces.ron.txt").read_text().replace("desert_base_sand", opt("--sand", "desert_base_sand"))
edit("data/pieces.ron", "cactus_saguaro", ("    ],\n    parts: [\n", pieces + "    ],\n    parts: [\n"))
block = (HERE / "kit_scene.rs.txt").read_text().replace('"meadow_base"', f'"{opt("--ground", "meadow_base")}"')
edit("crates/hex-render/src/kit_scene.rs", "block_desert_props",
     ("    block_waterfalls(&mut v);\n", "    block_waterfalls(&mut v);\n    block_desert_props(&mut v);\n"),
     ("fn block_waterfalls(v: &mut Vec<Placement>) {\n", block + "fn block_waterfalls(v: &mut Vec<Placement>) {\n"))
edit("crates/hex-assets/src/kit_manifest.rs", '"water", "desert"',
     ('pub const PACKS: [&str; 6] = [CORE_PACK, "props", "forest", "hero", "village", "water"];',
      'pub const PACKS: [&str; 7] = [\n    CORE_PACK, "props", "forest", "hero", "village", "water", "desert",\n];'))
edit("crates/hex-play/src/play/packs.rs", '"water", "desert"',
     ('vec![CORE_PACK, "props", "forest", "hero", "village", "water"]',
      'vec![\n                CORE_PACK, "props", "forest", "hero", "village", "water", "desert"\n            ]'))
edit("crates/hex-render/src/hooks.rs", '"shrub_desert"',
     ('pub const EVERGREEN_PIECES: [&str; 2] = ["tree_forest", "sapling_spruce"];',
      'pub const EVERGREEN_PIECES: [&str; 6] = [\n    "tree_forest",\n    "sapling_spruce",\n    "shrub_desert",\n'
      '    "cactus_saguaro",\n    "cactus_column",\n    "cactus_barrel",\n];'))
edit("crates/hex-play/src/walk/tests.rs", '"sandstone_',
     ('        ("boulder_granite*", "rock"),\n',
      '        ("boulder_granite*", "rock"),\n        ("sandstone_*", "rock"),\n        ("cactus_*", "tree"),\n'),
     ('            || piece.starts_with("outcrop_granite")\n            || piece == VIADUCT_PIER\n',
      '            || piece.starts_with("outcrop_granite")\n            || piece.starts_with("sandstone_")\n'
      '            || piece == VIADUCT_PIER\n'))
