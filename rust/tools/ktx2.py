#!/usr/bin/env python3
"""Convert assets-src textures to KTX2 (UASTC, zstd, full mip chains).

Sources live in rust/game/assets-src/textures; outputs mirror the tree under
rust/game/assets/textures. Conversion is incremental by mtime; pass -f/--force
to re-encode everything. Requires `toktx` from KTX-Software (v4.4+).

Special cases:
- textures/terrain/*.png are baked into one layered array (terrain/array.ktx2)
  in the layer order the terrain shader expects; water.png is additionally
  encoded standalone for the river material.
- Non-power-of-two sources are resized to the next power of two at encode
  time (UASTC needs block-aligned dimensions); sprites render through
  custom_size so the stretch is invisible.
"""

import argparse
import struct
import subprocess
import sys
from pathlib import Path

GAME_DIR = Path(__file__).resolve().parent.parent / "game"
SRC_DIR = GAME_DIR / "assets-src" / "textures"
DST_DIR = GAME_DIR / "assets" / "textures"

TOKTX = "toktx"
TOKTX_ARGS = [
    "--t2",
    "--encode", "uastc",
    "--uastc_rdo_l", "1.0",
    "--zcmp", "18",
    "--genmipmap",
]

# Layer order of the terrain array texture. Must match the terrain ids used by
# rendering/src/shaders/terrain.wgsl (see rendering/src/terrain/setup.rs).
TERRAIN_LAYERS = [
    "deepWater",
    "water",
    "tropical",
    "savanna",
    "desert",
    "temperate",
    "tundra",
    "arctic",
    "beach",
]

# Layer order of the decors array texture. Must match DecorLayer in
# rendering/src/quads/material.rs.
DECOR_LAYERS = [
    "mountain",
    "tree-temperate-1",
    "tree-tropical-4",
]


def png_size(path: Path) -> tuple[int, int]:
    with path.open("rb") as file:
        header = file.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        raise ValueError(f"{path} is not a PNG")
    width, height = struct.unpack(">II", header[16:24])
    return width, height


def next_pot(value: int) -> int:
    return 1 << (value - 1).bit_length()


def resize_args(sources: list[Path]) -> list[str]:
    width, height = png_size(sources[0])
    if width & (width - 1) == 0 and height & (height - 1) == 0:
        return []
    return ["--resize", f"{next_pot(width)}x{next_pot(height)}"]


def needs_rebuild(sources: list[Path], target: Path, force: bool) -> bool:
    if force or not target.exists():
        return True
    target_mtime = target.stat().st_mtime
    return any(source.stat().st_mtime > target_mtime for source in sources)


def convert(sources: list[Path], target: Path, extra_args: list[str]) -> bool:
    target.parent.mkdir(parents=True, exist_ok=True)
    args = [TOKTX, *TOKTX_ARGS, *extra_args, *resize_args(sources)]
    result = subprocess.run(
        [*args, str(target), *(str(source) for source in sources)],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        print(f"FAILED {target.relative_to(GAME_DIR)}:\n{result.stderr}", file=sys.stderr)
        return False
    print(f"encoded {target.relative_to(GAME_DIR)}")
    return True


def targets() -> list[tuple[list[Path], Path, list[str]]]:
    terrain_dir = SRC_DIR / "terrain"
    decors_dir = SRC_DIR / "decors"
    jobs = [
        (
            [terrain_dir / f"{name}.png" for name in TERRAIN_LAYERS],
            DST_DIR / "terrain" / "array.ktx2",
            # The sources mix RGB and RGBA; array layers must agree, so force
            # RGBA (what the shader samples anyway).
            ["--layers", str(len(TERRAIN_LAYERS)), "--target_type", "RGBA"],
        ),
        (
            [decors_dir / f"{name}.png" for name in DECOR_LAYERS],
            DST_DIR / "decors" / "array.ktx2",
            ["--layers", str(len(DECOR_LAYERS)), "--target_type", "RGBA"],
        ),
        ([terrain_dir / "water.png"], DST_DIR / "terrain" / "water.ktx2", []),
    ]
    for source in sorted(SRC_DIR.rglob("*.png")):
        if source.is_relative_to(terrain_dir) or source.is_relative_to(decors_dir):
            continue
        target = DST_DIR / source.relative_to(SRC_DIR).with_suffix(".ktx2")
        jobs.append(([source], target, []))
    return jobs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-f", "--force", action="store_true", help="re-encode everything")
    options = parser.parse_args()

    failed = 0
    for sources, target, extra_args in targets():
        if not needs_rebuild(sources, target, options.force):
            continue
        if not convert(sources, target, extra_args):
            failed += 1
    if failed:
        print(f"{failed} conversion(s) failed", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
