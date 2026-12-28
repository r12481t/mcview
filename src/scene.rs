//! `scene.json` export and heuristic diagnostics.

use crate::render::V;
use crate::schematic::World;
use anyhow::Result;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
pub(crate) struct SceneBlock<'a> {
    pub(crate) position: [i32; 3],
    pub(crate) name: &'a str,
    pub(crate) properties: &'a HashMap<String, String>,
    pub(crate) color: [u8; 3],
    pub(crate) group_candidates: Vec<&'static str>,
}

#[derive(Serialize)]
pub(crate) struct Diagnostic {
    pub(crate) kind: &'static str,
    pub(crate) confidence: &'static str,
    pub(crate) position: [i32; 3],
    pub(crate) message: String,
}

#[derive(Serialize)]
pub(crate) struct Scene<'a> {
    pub(crate) schema_version: u32,
    pub(crate) source: &'a str,
    pub(crate) bounds: Bounds,
    pub(crate) views: Vec<&'static str>,
    pub(crate) blocks: Vec<SceneBlock<'a>>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) group_notes: Vec<&'static str>,
}

#[derive(Serialize)]
pub(crate) struct Bounds {
    pub(crate) min: [i32; 3],
    pub(crate) max: [i32; 3],
    pub(crate) block_count: usize,
}

pub(crate) fn diagnostics(world: &World, min: [i32; 3], max: [i32; 3]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut voids = std::collections::HashSet::new();
    for (&(x, y, z), c) in world {
        let n = c
            .state
            .name
            .strip_prefix("minecraft:")
            .unwrap_or(&c.state.name);
        let gravity = n == "sand"
            || n == "red_sand"
            || n == "gravel"
            || n.ends_with("_concrete_powder")
            || n == "anvil"
            || n == "chipped_anvil"
            || n == "damaged_anvil";
        if gravity && !world.contains_key(&(x, y - 1, z)) && out.len() < 250 {
            out.push(Diagnostic {
                kind: "unsupported_gravity_block",
                confidence: "medium",
                position: [x, y, z],
                message: format!("{n} has no block directly beneath it; verify intended support"),
            });
        }
        let decorative = n.contains("flower")
            || n.contains("grass")
            || n.contains("torch")
            || n.contains("button")
            || n.contains("lever")
            || n.contains("vine")
            || n.contains("sapling")
            || n.contains("sign");
        if !decorative && c.alpha == 255 {
            let neighbors = [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ];
            if neighbors
                .iter()
                .all(|(dx, dy, dz)| !world.contains_key(&(x + dx, y + dy, z + dz)))
                && out.len() < 250
            {
                out.push(Diagnostic {
                    kind: "isolated_block_candidate",
                    confidence: "low",
                    position: [x, y, z],
                    message: format!("{n} has no face-adjacent blocks; it may be intentional decoration or a detached block"),
                });
            }
        }
        for p in [(x + 1, y, z), (x - 1, y, z), (x, y, z + 1), (x, y, z - 1)] {
            if world.contains_key(&p)
                || !voids.insert(p)
                || p.1 <= min[1]
                || p.1 >= max[1]
                || out.len() + voids.len() > 500
            {
                continue;
            }
            let [vx, vy, vz] = [p.0, p.1, p.2];
            let (boundary, sides) = if vx == min[0] || vx == max[0] {
                (
                    true,
                    [
                        (vx, vy - 1, vz),
                        (vx, vy + 1, vz),
                        (vx, vy, vz - 1),
                        (vx, vy, vz + 1),
                    ],
                )
            } else if vz == min[2] || vz == max[2] {
                (
                    true,
                    [
                        (vx, vy - 1, vz),
                        (vx, vy + 1, vz),
                        (vx - 1, vy, vz),
                        (vx + 1, vy, vz),
                    ],
                )
            } else {
                (false, [(vx, vy, vz); 4])
            };
            if boundary && sides.iter().all(|q| world.contains_key(q)) && out.len() < 250 {
                out.push(Diagnostic {
                    kind: "facade_opening_candidate",
                    confidence: "low",
                    position: [vx, vy, vz],
                    message: "small framed opening in the schematic boundary; could be a deliberate window or doorway".into(),
                });
            }
        }
    }
    out
}

pub(crate) fn scene_json(world: &World, source: &str) -> Result<String> {
    let min = [0, 1, 2].map(|i| world.keys().map(|p| [p.0, p.1, p.2][i]).min().unwrap_or(0));
    let max = [0, 1, 2].map(|i| world.keys().map(|p| [p.0, p.1, p.2][i]).max().unwrap_or(0));
    let mut blocks = Vec::with_capacity(world.len());
    for (&(x, y, z), c) in world {
        let n = c
            .state
            .name
            .strip_prefix("minecraft:")
            .unwrap_or(&c.state.name);
        let mut groups = Vec::new();
        if y >= min[1] + (max[1] - min[1]) * 2 / 3
            && (n.ends_with("_stairs") || n.ends_with("_slab") || n.contains("roof"))
        {
            groups.push("roof_candidate");
        }
        if y <= min[1] + (max[1] - min[1]) / 5
            && (n.contains("planks")
                || n.contains("stone")
                || n.contains("log")
                || n.contains("dirt"))
        {
            groups.push("floor_candidate");
        }
        let boundary = x == min[0] || x == max[0] || z == min[2] || z == max[2];
        if boundary
            && y > min[1] + (max[1] - min[1]) / 5
            && y < max[1]
            && (n.contains("planks")
                || n.contains("stone")
                || n.contains("log")
                || n.ends_with("_glass")
                || n.ends_with("_pane"))
        {
            groups.push("wall_candidate");
        }
        blocks.push(SceneBlock {
            position: [x, y, z],
            name: &c.state.name,
            properties: &c.state.props,
            color: c.color,
            group_candidates: groups,
        });
    }
    blocks.sort_by_key(|b| b.position);
    let scene = Scene {
        schema_version: 1,
        source,
        bounds: Bounds { min, max, block_count: world.len() },
        views: V.iter().map(|v| v.name).chain(std::iter::once("top")).collect(),
        blocks,
        diagnostics: diagnostics(world, min, max),
        group_notes: vec![
            "Diagnostics are heuristic review prompts, not proof of defects.",
            "Candidates are heuristic labels only; they do not modify or hide blocks.",
            "Boundary-based wall detection can miss inset walls and label exposed boundary structures.",
            "Roof/floor suggestions use height and block-name hints; review before using them.",
        ],
    };
    Ok(serde_json::to_string_pretty(&scene)?)
}
