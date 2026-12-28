//! Fallback block colors and microcell shape generation.

use crate::schematic::{Cell, State, World};
use std::collections::HashMap;

/// Edge length of a block in microcell units.
pub(crate) const MICRO: i32 = 4;

pub(crate) fn color(s: &State) -> ([u8; 3], u8) {
    let n = s.name.strip_prefix("minecraft:").unwrap_or(&s.name);
    let c = match n {
        "stone_bricks" => [121, 124, 128],
        "mossy_stone_bricks" => [100, 111, 100],
        "cracked_stone_bricks" => [111, 114, 117],
        "cobblestone" => [112, 113, 111],
        "deepslate_bricks" => [65, 68, 75],
        "obsidian" => [37, 28, 63],
        "nether_portal" => [171, 78, 210],
        "spruce_planks" | "spruce_stairs" | "spruce_slab" => [151, 103, 64],
        "dark_oak_planks" | "dark_oak_stairs" | "dark_oak_slab" => [91, 61, 39],
        "spruce_log" => [101, 72, 46],
        "dark_oak_log" => [72, 49, 31],
        "oak_log" => [139, 111, 76],
        "glass" => [150, 211, 224],
        "glass_pane" => [158, 221, 233],
        "water" => [63, 118, 228],
        "farmland" => [114, 76, 51],
        "dirt" => [127, 91, 59],
        "grass_block" => [96, 142, 72],
        "sand" => [209, 195, 137],
        "wheat" => [201, 173, 74],
        "carrots" => [91, 151, 52],
        "potatoes" => [145, 141, 67],
        "sugar_cane" => [107, 166, 74],
        "furnace" => [102, 106, 110],
        "blast_furnace" => [96, 101, 105],
        "smoker" => [111, 83, 63],
        "chest" => [169, 110, 50],
        "barrel" => [133, 87, 50],
        "crafting_table" => [139, 93, 52],
        "lantern" => [255, 190, 74],
        "soul_lantern" => [87, 190, 207],
        "campfire" => [222, 129, 49],
        "flowering_azalea_leaves" | "azalea_leaves" => [78, 137, 74],
        "red_bed" => [190, 59, 58],
        "blue_bed" => [52, 99, 180],
        "gray_carpet" => [99, 99, 102],
        "bookshelf" => [140, 97, 57],
        "spruce_fence" => [127, 88, 54],
        "dark_oak_fence" => [77, 51, 34],
        "spruce_fence_gate" => [119, 83, 51],
        "stone_brick_wall" => [113, 116, 121],
        "spruce_trapdoor" => [139, 96, 56],
        "dark_oak_trapdoor" => [84, 57, 38],
        "ladder" => [156, 119, 76],
        "chain" => [102, 105, 109],
        "potted_azalea_bush" => [91, 142, 78],
        "potted_poppy" | "poppy" => [198, 67, 66],
        _ if n.contains("leaves") => [75, 137, 77],
        _ if n.contains("flower") => [204, 107, 143],
        _ if n.contains("stairs") => [129, 91, 60],
        _ if n.contains("planks") => [145, 99, 60],
        _ if n.contains("log") => [105, 75, 48],
        _ => [154, 143, 122],
    };
    let a = if n == "water" {
        220
    } else if matches!(n, "glass" | "glass_pane" | "nether_portal") {
        190
    } else {
        255
    };
    (c, a)
}

pub(crate) fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    [
        (c[0] as f32 * k).clamp(0., 255.) as u8,
        (c[1] as f32 * k).clamp(0., 255.) as u8,
        (c[2] as f32 * k).clamp(0., 255.) as u8,
    ]
}

pub(crate) fn shape(
    out: &mut HashMap<(i32, i32, i32), Cell>,
    pos: (i32, i32, i32),
    cell: &Cell,
    world: &World,
) {
    let connects = |dir: &str, delta: (i32, i32, i32)| {
        let explicit = cell.state.p(dir, "unknown");
        if explicit == "true" {
            return true;
        }
        if explicit == "false" {
            return false;
        }
        world
            .get(&(pos.0 + delta.0, pos.1 + delta.1, pos.2 + delta.2))
            .map(|other| {
                let n = other
                    .state
                    .name
                    .strip_prefix("minecraft:")
                    .unwrap_or(&other.state.name);
                n.ends_with("_fence")
                    || n.ends_with("_wall")
                    || n.ends_with("_fence_gate")
                    || (!n.ends_with("_stairs")
                        && !n.ends_with("_slab")
                        && !n.ends_with("_pane")
                        && !n.ends_with("_leaves")
                        && !n.ends_with("_carpet")
                        && !n.ends_with("_door")
                        && !n.ends_with("_trapdoor")
                        && other.alpha == 255)
            })
            .unwrap_or(false)
    };
    let s = &cell.state;
    let n = s.name.strip_prefix("minecraft:").unwrap_or(&s.name);
    let mut q = Vec::new();
    let mut pillow_q = Vec::new();
    let unit = MICRO / 2;
    let mut cub = |x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32| {
        for x in x0 * unit..x1 * unit {
            for y in y0 * unit..y1 * unit {
                for z in z0 * unit..z1 * unit {
                    q.push((x, y, z));
                }
            }
        }
    };

    if n.ends_with("_stairs") {
        cub(0, 2, 0, 1, 0, 2);
        let facing = s.p("facing", "north");
        let sh = s.p("shape", "straight");
        let (rear, left) = match facing {
            "south" => ('z', "low"),
            "east" => ('x', "low"),
            "west" => ('x', "high"),
            _ => ('z', "high"),
        };
        let mut cells = Vec::new();
        for a in 0..2 {
            for b in 0..2 {
                let rear_half = match rear {
                    'x' => {
                        if rear == 'x' {
                            if facing == "east" {
                                a == 0
                            } else {
                                a == 1
                            }
                        } else {
                            false
                        }
                    }
                    _ => {
                        if facing == "north" {
                            b == 1
                        } else {
                            b == 0
                        }
                    }
                };
                let side_half = match (facing, a, b) {
                    ("north", _, _) => {
                        if left == "low" {
                            a == 0
                        } else {
                            a == 1
                        }
                    }
                    ("south", _, _) => {
                        if left == "low" {
                            a == 1
                        } else {
                            a == 0
                        }
                    }
                    ("east", _, _) => {
                        if left == "low" {
                            b == 0
                        } else {
                            b == 1
                        }
                    }
                    _ => {
                        if left == "low" {
                            b == 1
                        } else {
                            b == 0
                        }
                    }
                };
                let selected = match sh {
                    "outer_left" => rear_half && side_half,
                    "outer_right" => rear_half && !side_half,
                    "inner_left" => rear_half || (!rear_half && side_half),
                    "inner_right" => rear_half || (!rear_half && !side_half),
                    _ => rear_half,
                };
                if selected {
                    cells.push((a, b));
                }
            }
        }
        for (a, b) in cells {
            cub(a, a + 1, 1, 2, b, b + 1);
        }
        if s.p("half", "bottom") == "top" {
            q = q
                .into_iter()
                .map(|(x, y, z)| (x, MICRO - 1 - y, z))
                .collect();
        }
    } else if n.ends_with("_bed") {
        cub(0, 2, 0, 1, 0, 2);
        if s.p("part", "foot") == "head" {
            match s.p("facing", "north") {
                "north" => {
                    for x in 0..4 {
                        for z in 0..2 {
                            pillow_q.push((x, 1, z))
                        }
                    }
                }
                "south" => {
                    for x in 0..4 {
                        for z in 2..4 {
                            pillow_q.push((x, 1, z))
                        }
                    }
                }
                "east" => {
                    for x in 2..4 {
                        for z in 0..4 {
                            pillow_q.push((x, 1, z))
                        }
                    }
                }
                _ => {
                    for x in 0..2 {
                        for z in 0..4 {
                            pillow_q.push((x, 1, z))
                        }
                    }
                }
            }
        }
    } else if n.ends_with("_slab") || n.ends_with("_carpet") {
        if s.p("type", "bottom") == "top" {
            cub(0, 2, 1, 2, 0, 2)
        } else {
            cub(0, 2, 0, 1, 0, 2)
        }
    } else if n.ends_with("_fence") && !n.ends_with("_fence_gate") {
        cub(0, 1, 0, 2, 0, 1);
        cub(1, 2, 0, 2, 1, 2);
        for (dir, delta) in [
            ("north", (0, 0, -1)),
            ("south", (0, 0, 1)),
            ("west", (-1, 0, 0)),
            ("east", (1, 0, 0)),
        ] {
            if connects(dir, delta) {
                match dir {
                    "north" => cub(0, 2, 0, 2, 0, 1),
                    "south" => cub(0, 2, 0, 2, 1, 2),
                    "west" => cub(0, 1, 0, 2, 0, 2),
                    _ => cub(1, 2, 0, 2, 0, 2),
                }
            }
        }
    } else if n.ends_with("_wall") {
        cub(0, 1, 0, 2, 0, 1);
        cub(1, 2, 0, 2, 1, 2);
        for (dir, delta) in [
            ("north", (0, 0, -1)),
            ("south", (0, 0, 1)),
            ("west", (-1, 0, 0)),
            ("east", (1, 0, 0)),
        ] {
            let prop = s.p(dir, "unknown");
            if prop != "none" && (prop != "unknown" || connects(dir, delta)) {
                match dir {
                    "north" => cub(0, 2, 0, 2, 0, 1),
                    "south" => cub(0, 2, 0, 2, 1, 2),
                    "west" => cub(0, 1, 0, 2, 0, 2),
                    _ => cub(1, 2, 0, 2, 0, 2),
                }
            }
        }
    } else if n.ends_with("_pane") {
        for x in 1..3 {
            for y in 0..MICRO {
                for z in 1..3 {
                    q.push((x, y, z));
                }
            }
        }
        for (dir, delta) in [
            ("north", (0, 0, -1)),
            ("south", (0, 0, 1)),
            ("west", (-1, 0, 0)),
            ("east", (1, 0, 0)),
        ] {
            if !connects(dir, delta) {
                continue;
            }
            match dir {
                "north" => {
                    for z in 0..2 {
                        for x in 1..3 {
                            for y in 0..MICRO {
                                q.push((x, y, z));
                            }
                        }
                    }
                }
                "south" => {
                    for z in 2..MICRO {
                        for x in 1..3 {
                            for y in 0..MICRO {
                                q.push((x, y, z));
                            }
                        }
                    }
                }
                "west" => {
                    for x in 0..2 {
                        for z in 1..3 {
                            for y in 0..MICRO {
                                q.push((x, y, z));
                            }
                        }
                    }
                }
                _ => {
                    for x in 2..MICRO {
                        for z in 1..3 {
                            for y in 0..MICRO {
                                q.push((x, y, z));
                            }
                        }
                    }
                }
            }
        }
    } else if n == "ladder" || n == "chain" {
        if matches!(s.p("facing", "north"), "east" | "west") {
            cub(0, 2, 0, 2, 0, 1)
        } else {
            cub(0, 1, 0, 2, 0, 2)
        }
    } else if n.ends_with("_door") {
        let facing = s.p("facing", "north");
        let facing = if s.p("open", "false") == "true" {
            match facing {
                "north" => "east",
                "east" => "south",
                "south" => "west",
                _ => "north",
            }
        } else {
            facing
        };
        match facing {
            "north" => cub(0, 2, 0, 2, 0, 1),
            "south" => cub(0, 2, 0, 2, 1, 2),
            "west" => cub(0, 1, 0, 2, 0, 2),
            _ => cub(1, 2, 0, 2, 0, 2),
        }
    } else if n.ends_with("_trapdoor") {
        if s.p("open", "false") == "true" {
            match s.p("facing", "north") {
                "south" => cub(0, 2, 0, 2, 1, 2),
                "west" => cub(0, 1, 0, 2, 0, 2),
                "east" => cub(1, 2, 0, 2, 0, 2),
                _ => cub(0, 2, 0, 2, 0, 1),
            }
        } else if s.p("half", "bottom") == "top" {
            cub(0, 2, 1, 2, 0, 2)
        } else {
            cub(0, 2, 0, 1, 0, 2)
        }
    } else if n.ends_with("_bed") || n.ends_with("_pressure_plate") {
        cub(0, 2, 0, 1, 0, 2)
    } else if matches!(
        n,
        "wheat" | "carrots" | "potatoes" | "beetroots" | "nether_wart"
    ) {
        cub(0, 2, 0, 2, 0, 1);
        cub(0, 1, 0, 2, 0, 2)
    } else if n.contains("flower")
        || n.contains("poppy")
        || n.contains("tulip")
        || n == "fern"
        || n == "tall_grass"
        || n == "sugar_cane"
    {
        cub(0, 2, 0, 2, 0, 1);
        cub(0, 1, 0, 2, 0, 2)
    } else if n == "campfire" {
        cub(0, 2, 0, 1, 0, 2);
        if s.p("lit", "true") == "true" {
            cub(0, 2, 1, 2, 0, 1);
            cub(0, 1, 1, 2, 0, 2)
        } else {
            cub(0, 2, 0, 1, 0, 1);
            cub(1, 2, 0, 1, 1, 2)
        }
    } else if n == "lantern" || n == "soul_lantern" {
        cub(0, 2, 0, 1, 0, 2);
        if s.p("hanging", "false") == "true" {
            cub(0, 1, 1, 2, 0, 1)
        }
    } else {
        cub(0, 2, 0, 2, 0, 2)
    };
    let (bx, by, bz) = (pos.0 * MICRO, pos.1 * MICRO, pos.2 * MICRO);
    for (x, y, z) in q {
        out.insert((bx + x, by + y, bz + z), cell.clone());
    }
    for (x, y, z) in pillow_q {
        out.insert(
            (bx + x, by + y, bz + z),
            Cell {
                color: [225, 218, 195],
                alpha: cell.alpha,
                state: cell.state.clone(),
            },
        );
    }
}
