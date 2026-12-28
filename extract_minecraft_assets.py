#!/usr/bin/env python3
"""Extract only vanilla block rendering assets from a local Minecraft Java version JAR.

Usage: python3 extract_minecraft_assets.py <version.jar> <output-directory>
The output contains assets/minecraft/{textures/block,models/block,blockstates}.
"""
from __future__ import annotations
import argparse
from pathlib import Path, PurePosixPath
from zipfile import ZipFile

KEEP = (
    "assets/minecraft/textures/block/",
    "assets/minecraft/models/block/",
    "assets/minecraft/blockstates/",
)

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path, help="Minecraft Java version JAR from the official launcher installation")
    parser.add_argument("output", type=Path, help="Destination folder for extracted block assets")
    args = parser.parse_args()
    if not args.jar.is_file():
        parser.error(f"JAR not found: {args.jar}")
    args.output.mkdir(parents=True, exist_ok=True)
    copied = 0
    with ZipFile(args.jar) as archive:
        for item in archive.infolist():
            if item.is_dir() or not item.filename.startswith(KEEP):
                continue
            rel = PurePosixPath(item.filename)
            if rel.is_absolute() or ".." in rel.parts:
                continue
            target = args.output.joinpath(*rel.parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(item) as src, target.open("wb") as dst:
                dst.write(src.read())
            copied += 1
    if copied == 0:
        raise SystemExit("No vanilla block assets found in that JAR; check it is a Minecraft Java version JAR.")
    print(f"Extracted {copied} block asset files into {args.output.resolve()}")

if __name__ == "__main__":
    main()
