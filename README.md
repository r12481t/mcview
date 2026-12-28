# mcview

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-edition%202021-orange.svg)](Cargo.toml)

`mcview` is a local Rust visual-inspection tool for Minecraft builds. It reads Litematica `.litematic` and Sponge v1/v2 `.schem` files and renders multi-angle views, cutaways, layers, and machine-readable scene data. Its goal is helping builders and AI systems inspect the build itself—not producing a block report.

## Highlights

- **Multi-angle previews** — standard orthographic views, an isometric set with 2× supersampling and Lanczos downsampling, a contact sheet, and height/depth cutaways.
- **Layered inspection** — per-height layer maps (`layer_y*.png`) for walking a build top to bottom.
- **Machine-readable output** — a versioned `scene.json` with block coordinates, names, properties, bounds, candidate groups, and heuristic diagnostics.
- **Focused cutaways** — hide candidate groups, individual block types, or arbitrary cuboids to render a single subject.
- **Local assets only** — vanilla assets are never bundled or downloaded; you point mcview at assets extracted from your own Minecraft installation.

## Quick start

Requirements: Rust/Cargo. To build from source:

```sh
cargo build --release
./target/release/mcview build.litematic previews
```

Or, on Linux x86-64, use the included prebuilt executable:

```sh
./mcview-linux-x86_64 build.litematic previews
```

To render Sponge schematics, pass the `.schem` file the same way:

```sh
./mcview-linux-x86_64 build.schem previews
```

`render.sh` is a thin wrapper around `cargo run --release` for convenience:

```sh
./render.sh build.litematic previews
```

### Getting textures

Vanilla assets are not included. For Minecraft Java Edition, use a locally installed version JAR and extract only the blockstates, models, and textures:

```sh
python3 extract_minecraft_assets.py /path/to/<version>.jar ./minecraft-assets
```

Then render with:

```sh
./target/release/mcview build.litematic previews --textures ./minecraft-assets
```

The helper reads a local JAR; it does not download or redistribute Minecraft assets. Typical JAR locations:

- Windows: `%AppData%\.minecraft\versions\<version>\<version>.jar`
- macOS: `~/Library/Application Support/minecraft/versions/<version>/<version>.jar`
- Linux: `~/.minecraft/versions/<version>/<version>.jar`

Without `--textures`, mcview falls back to simplified colors and shapes.

## Outputs

Running mcview writes the following files into the output directory:

| File | Description |
| --- | --- |
| `front.png`, `front_left.png`, `front_right.png`, `rear.png`, `left.png`, `right.png` | Standard orthographic views (960×720) |
| `top.png` | Top-down orthographic view |
| `contact_sheet.png` | Composite contact sheet of all rendered views |
| `upper_cutaway.png` | Front view with the top third by height removed |
| `front_cutaway.png` | Front view clipped at the midpoint depth |
| `layer_y*.png` | One top-down layer map per 3-block height step |
| `selection_cutaway.png` | Rendered view using hide selectors (only when hide options are given) |
| `scene.json` | Versioned machine-readable scene data (schema version 1) |

Isometric views use 2× supersampling and Lanczos downsampling for anti-aliased edges.

## CLI reference

```
mcview <build.litematic|build.schem> [output-dir]
    [--textures ASSETS_DIR]
    [--hide-candidate roof_candidate|wall_candidate|floor_candidate]
    [--hide-block NAME]
    [--hide-region x1,y1,z1:x2,y2,z2]
```

Run `mcview --help` (or `-h`) to print this usage line.

| Option | Arguments | Description |
| --- | --- | --- |
| input file | path | A `.litematic` or `.schem` file. Required. |
| `[output-dir]` | path | Where previews and `scene.json` are written. Defaults to the current directory. |
| `--textures` | path | Directory containing `assets/minecraft/` extracted with `extract_minecraft_assets.py`. Enables textured rendering. |
| `--hide-candidate` | `roof_candidate` · `wall_candidate` · `floor_candidate` | Hide blocks mcview heuristically assigned to that candidate group. Repeatable. |
| `--hide-block` | block name | Hide an exact namespaced (`minecraft:glass`) or unnamespaced (`glass`) block name. Repeatable. |
| `--hide-region` | `x1,y1,z1:x2,y2,z2` | Hide every block inside the inclusive cuboid between the two corners; endpoints may be given in either order. Repeatable. |

Options can be repeated and combined; matching blocks are hidden as a union, and a `selection_cutaway.png` is produced from everything that remains.

### Hide selectors example

```sh
./mcview-linux-x86_64 build.litematic previews \
  --hide-candidate roof_candidate \
  --hide-block minecraft:glass \
  --hide-region -3,4,2:5,10,8
```

## Scene data

`scene.json` (schema version 1) contains block coordinates/names/properties, bounds, view names, candidate groups, and heuristic diagnostics. See [docs/scene-json.md](docs/scene-json.md) for the full schema reference and examples.

## Rendering and inspection details

With assets supplied, mcview resolves blockstate variants and multipart conditions, follows parent-model elements and texture aliases, builds per-face model geometry, and samples model UVs. It applies model rotations for stairs, doors, beds, fences, and panes. Pane/fence connections are inferred from adjacent blocks when directional state properties are absent. Transparent faces are composited after opaque geometry and depth-tested against opaque surfaces.

Many details remain approximate: UV rotations, biome/tint colors, animated textures, special block-entity rendering, and some complex models are not fully supported. Beds and campfires use simplified inspection geometry; the renderer is not a replacement for viewing the schematic in Minecraft. Without `--textures`, mcview falls back to simplified colors/shapes.

`upper_cutaway.png` removes the top third by height; `front_cutaway.png` clips at the midpoint depth. These are deterministic clips, not semantic roof detection. Scene diagnostics and group labels are heuristic prompts; they can misidentify intentional features.

## Project layout

- `src/main.rs` — CLI entry point and top-level test module.
- `src/nbt.rs` — NBT (Named Binary Tag) reader used by both schematic formats.
- `src/schematic.rs` — Litematica and Sponge schematic loaders, plus their fixture-based tests.
- `src/geometry.rs` — microcell block geometry and fallback colors for blocks without assets.
- `src/model.rs` — Minecraft model/texture resolution from `assets/minecraft`.
- `src/render.rs` — software rasterizer (depth buffer, supersampling, cutaway views).
- `src/scene.rs` — `scene.json` export and heuristic diagnostics.
- `extract_minecraft_assets.py` — local Java JAR asset extractor.
- `render.sh` — convenience wrapper around `cargo run --release`.
- `mcview-linux-x86_64` — prebuilt Linux x86_64 executable (no build step required).
- `docs/` — additional documentation.
- `.github/` — CI, release, and prebuilt-refresh workflows, plus issue/PR templates.

## Testing

```sh
cargo test
```

The test suite covers block shapes (slabs, stairs, trapdoors, fences, crops), texture alias resolution, per-face UV mapping, blockstate variant selection, scene JSON export, and diagnostics. Schematic loading is tested with real-format fixtures: in-memory, gzip-compressed Litematica and Sponge files are built byte-for-byte and loaded through the production `load()` path, covering palette decoding, bit-packed `BlockStates`, multi-byte Sponge varints, and packed-index position mapping.

## Releases

Pushing a `v*` tag triggers the Release workflow (`.github/workflows/release.yml`), which runs the test suite, builds a release binary, and publishes a GitHub release with these assets:

- `mcview-linux-x86_64` — the Linux x86_64 binary, the same artifact the repository ships.
- `mcview-linux-x86_64.tar.gz` — a portable archive of the same binary.

To keep the checked-in `mcview-linux-x86_64` from going stale, the Refresh prebuilt binary workflow (`.github/workflows/refresh-prebuilt.yml`) rebuilds it from the current source on every push to `main` (and can also be triggered manually from the Actions tab) and commits the refreshed binary back automatically.

## FAQ

**Do I need Minecraft installed?**
Only if you want textured rendering. Without `--textures`, mcview renders with simplified colors and shapes, and no game files are needed.

**Is Minecraft asset redistribution allowed?**
No, and mcview does not do it. The asset helper extracts from a JAR you already own, keeping only block textures, block models, and blockstates in the output.

**Which schematic formats are supported?**
Litematica `.litematic` files and Sponge v1/v2 `.schem` files.

**Why do cutaways not match what I see in-game?**
The cutaways are deterministic geometric clips, and several modeling details (UV rotations, tints, animations, block entities) are approximate. mcview is an inspection aid, not an in-game viewer.

**Can I use the prebuilt binary on other platforms?**
The bundled `mcview-linux-x86_64` runs on Linux x86_64. On other platforms, build from source with Cargo.

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening an issue or pull request.

## License

[MIT](LICENSE) — Copyright (c) 2026 Ruhan Tahlil Islam Britto.
