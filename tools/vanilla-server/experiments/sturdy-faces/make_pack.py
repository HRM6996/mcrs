"""Write the data pack of the experiments on sturdy faces, docs/spec/block-support.md and
docs/spec/worldgen-feature.md.

Usage: python3 -I make_pack.py <repository root> <output folder>

The pack `sturdy-faces` adds two features. `t:sturdy_up` puts `minecraft:gold_block` only when
the block predicate `minecraft:has_sturdy_face` is true for the top face of the block below.
`t:pickle` is a `minecraft:simple_block` of `minecraft:sea_pickle`.
"""
import json
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
out = pathlib.Path(sys.argv[2])
version = json.loads((root / "assets/minecraft/version.json").read_text())
pack_format = version["pack_version"]["data_major"]

files = {
    "worldgen/feature/sturdy_up.json": {
        "type": "minecraft:random_selector",
        "features": [],
        "default": {
            "feature": {"type": "minecraft:simple_block", "to_place": {"id": "minecraft:gold_block"}},
            "placement": [
                {
                    "type": "minecraft:block_predicate_filter",
                    "predicate": {"type": "minecraft:has_sturdy_face", "offset": [0, -1, 0], "direction": "up"},
                }
            ],
        },
    },
    "worldgen/feature/pickle.json": {
        "type": "minecraft:simple_block",
        "to_place": {"id": "minecraft:sea_pickle", "properties": {"pickles": "1", "waterlogged": "false"}},
    },
}

folder = out / "sturdy-faces"
folder.mkdir(parents=True, exist_ok=True)
(folder / "pack.mcmeta").write_text(json.dumps(
    {"pack": {"description": "sturdy-faces", "min_format": pack_format, "max_format": pack_format}}))
for path, value in files.items():
    target = folder / "data/t" / path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(json.dumps(value, indent=2))
print(folder)
