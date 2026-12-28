# mcview

`mcview` is a local Rust visual-inspection tool for Minecraft builds. It reads Litematica `.litematic` and Sponge v1/v2 `.schem` files and renders multi-angle views, cutaways, layers, and machine-readable scene data. Its goal is helping builders and AI systems inspect the build itself—not producing a block report.

## Build and run

Requirements: Rust/Cargo. To build from source:

```sh
cargo build --release
./target/release/mcview build.litematic previews
```

Or, on Linux x86-64, use the included `mcview-linux-x86_64` executable:

```sh
./mcview-linux-x86_64 build.litematic previews
```

To render Sponge schematics, pass the `.schem` file the same way.

Outputs include `front.png`, `front_left.png`, `front_right.png`, `rear.png`, `left.png`, `right.png`, `top.png`, `contact_sheet.png`, `upper_cutaway.png`, `front_cutaway.png`, `layer_y*.png`, and `scene.json`. Isometric views use 2× supersampling and Lanczos downsampling.

## Local Minecraft assets (not bundled)

Vanilla assets are not included. For Minecraft Java Edition, use a locally installed version JAR and extract only the blockstates, models, and textures:

```sh
python3 extract_minecraft_assets.py /path/to/<version>.jar ./minecraft-assets
```

Then render with:

```sh
./target/release/mcview build.litematic previews --textures ./minecraft-assets
```

The helper reads a local JAR; it does not download or redistribute Minecraft assets. Typical JAR locations:

- Windows: `%AppData%\\.minecraft\\versions\\<version>\\<version>.jar`
- macOS: `~/Library/Application Support/minecraft/versions/<version>/<version>.jar`
- Linux: `~/.minecraft/versions/<version>/<version>.jar`

## Rendering and inspection details

With assets supplied, mcview resolves blockstate variants and multipart conditions, follows parent-model elements and texture aliases, builds per-face model geometry, and samples model UVs. It applies model rotations for stairs, doors, beds, fences, and panes. Pane/fence connections are inferred from adjacent blocks when directional state properties are absent. Transparent faces are composited after opaque geometry and depth-tested against opaque surfaces.

Many details remain approximate: UV rotations, biome/tint colors, animated textures, special block-entity rendering, and some complex models are not fully supported. Beds and campfires use simplified inspection geometry; the renderer is not a replacement for viewing the schematic in Minecraft. Without `--textures`, mcview falls back to simplified colors/shapes.

`upper_cutaway.png` removes the top third by height; `front_cutaway.png` clips at the midpoint depth. These are deterministic clips, not semantic roof detection. Scene diagnostics and group labels are heuristic prompts; they can misidentify intentional features.

## Scene data and hide selectors

`scene.json` schema version 1 contains block coordinates/names/properties, bounds, view names, candidate groups, and heuristic diagnostics. Use hide selectors to make a focused cutaway:

```sh
./target/release/mcview build.litematic previews \\
  --hide-candidate roof_candidate \\
  --hide-block minecraft:glass \\
  --hide-region -3,4,2:5,10,8
```

`--hide-candidate` accepts `roof_candidate`, `wall_candidate`, or `floor_candidate`. `--hide-block` accepts an exact namespaced or unnamespaced block name. `--hide-region` hides an inclusive cuboid between two `x,y,z` corners; endpoints may be given in either order. Options can be repeated and combined; matching blocks are hidden as a union.

## Project files

- `src/main.rs` — CLI, schematic readers, geometry, renderer, scene JSON, tests.
- `extract_minecraft_assets.py` — local Java JAR asset extractor.
- `render.sh` — convenience wrapper.

Run tests with `cargo test`.
