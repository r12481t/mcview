# scene.json reference

Every mcview run writes a `scene.json` into the output directory. It is a
machine-readable description of the loaded schematic: the bounds, every
block with its state, rendered view names, heuristic group candidates, and
diagnostic notes. It is intended for downstream tooling (build validators,
AI inspection pipelines), not for humans to read directly.

The schema is versioned. Consumers should check `schema_version` and reject
or handle unknown versions.

## Top-level structure

```jsonc
{
  "schema_version": 1,
  "source": "build.litematic",
  "bounds": { "min": [0, 0, 0], "max": [31, 12, 44], "block_count": 812 },
  "views": ["front", "front_left", "front_right", "rear", "left", "right", "top"],
  "blocks": [ /* one entry per block, sorted by position */ ],
  "diagnostics": [ /* heuristic review prompts */ ],
  "group_notes": [ /* caveats about the heuristic labels */ ]
}
```

## Fields

| Field | Type | Description |
| --- | --- | --- |
| `schema_version` | number | Schema version. Currently `1`. |
| `source` | string | Path of the input file the scene was loaded from. |
| `bounds` | object | Overall extent of the build. |
| `bounds.min` | `[x, y, z]` | Minimum block coordinates (inclusive). |
| `bounds.max` | `[x, y, z]` | Maximum block coordinates (inclusive). |
| `bounds.block_count` | number | Number of blocks in the scene. |
| `views` | string[] | Rendered view names, including `top`. |
| `blocks` | object[] | One entry per block, sorted by position (x, then y, then z). |
| `diagnostics` | object[] | Heuristic issues for human review. |
| `group_notes` | string[] | Caveats about candidate labels and diagnostics. |

## Block entries

```jsonc
{
  "position": [12, 3, 8],
  "name": "minecraft:oak_stairs",
  "properties": { "facing": "north", "half": "bottom", "shape": "straight" },
  "color": [160, 124, 74],
  "group_candidates": ["roof_candidate"]
}
```

| Field | Type | Description |
| --- | --- | --- |
| `position` | `[x, y, z]` | Block coordinates. |
| `name` | string | Namespaced block name (e.g. `minecraft:oak_stairs`). |
| `properties` | object | Block state properties as recorded in the schematic. |
| `color` | `[r, g, b]` | RGB fallback color used when rendering without textures. |
| `group_candidates` | string[] | Heuristic group labels this block was assigned to (see below). May be empty. |

## Candidate groups

`group_candidates` values are heuristic labels only. They never modify or
hide blocks on their own — pass them to `--hide-candidate` explicitly to
use them in a selection cutaway.

| Group | Assigned when |
| --- | --- |
| `roof_candidate` | A block in the upper third of the build whose name ends in `_stairs`, `_slab`, or contains `roof`. |
| `floor_candidate` | A block in the bottom fifth whose name contains `planks`, `stone`, `log`, or `dirt`. |
| `wall_candidate` | A block on the build's boundary (min/max x or z), between the floor and roof bands, whose name contains `planks`, `stone`, `log`, or ends in `_glass` / `_pane`. |

Boundary-based wall detection can miss inset walls and can label exposed
boundary structures. Roof and floor suggestions use height and block-name
hints only — always review before relying on them.

## Diagnostics

Diagnostics are review prompts, not proof of defects. Each entry has:

| Field | Type | Description |
| --- | --- | --- |
| `kind` | string | Diagnostic kind (see below). |
| `confidence` | string | `low`, `medium`, or `high`. |
| `position` | `[x, y, z]` | Block coordinates the diagnostic refers to. |
| `message` | string | Human-readable explanation. |

Known kinds:

| Kind | Confidence | Meaning |
| --- | --- | --- |
| `unsupported_gravity_block` | medium | A gravity-affected block (sand, gravel, concrete powder, anvils) with no block directly beneath it. Verify the intended support. |
| `isolated_block_candidate` | low | A non-decorative, fully opaque block with no face-adjacent neighbors. May be intentional decoration or a detached block. |
| `facade_opening_candidate` | medium | A framed opening in a facade (inferred from surrounding solid blocks). |

Diagnostics are capped at 250 entries per scene.

## `group_notes`

Always included verbatim in every scene so consumers understand the limits
of the heuristics:

- Diagnostics are heuristic review prompts, not proof of defects.
- Candidates are heuristic labels only; they do not modify or hide blocks.
- Boundary-based wall detection can miss inset walls and label exposed boundary structures.
- Roof/floor suggestions use height and block-name hints; review before using them.
