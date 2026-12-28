//! mcview — local multi-angle renderer for Minecraft Litematica and Sponge schematics.

mod geometry;
mod model;
mod nbt;
mod render;
mod scene;
mod schematic;

use anyhow::{anyhow, bail, Result};
use model::init_textures;
use render::{contact, render, top, upper_cutaway_world, V};
use schematic::load;
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() -> Result<()> {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.is_empty() || a.iter().any(|x| x == "--help" || x == "-h") {
        println!(
            "mcview <build.litematic|build.schem> [output-dir] [--textures ASSETS_DIR] [--hide-candidate roof_candidate|wall_candidate|floor_candidate] [--hide-block NAME] [--hide-region x1,y1,z1:x2,y2,z2]\nWrites standard preview views, scene.json, and selection_cutaway.png when hide options are supplied."
        );
        return Ok(());
    }
    let input = PathBuf::from(&a[0]);
    let mut out = PathBuf::from("mcview-out");
    let mut i = 1;
    if i < a.len() && !a[i].starts_with("--") {
        out = PathBuf::from(&a[i]);
        i += 1;
    }
    let (mut candidates, mut names, mut regions, mut texture_path) = (
        Vec::<String>::new(),
        Vec::<String>::new(),
        Vec::<([i32; 3], [i32; 3])>::new(),
        None::<PathBuf>,
    );
    while i < a.len() {
        let flag = &a[i];
        i += 1;
        if i >= a.len() {
            bail!("missing value for {flag}");
        }
        let val = &a[i];
        i += 1;
        match flag.as_str() {
            "--textures" => texture_path = Some(PathBuf::from(val)),
            "--hide-candidate" => {
                if !["roof_candidate", "wall_candidate", "floor_candidate"].contains(&val.as_str())
                {
                    bail!("unknown candidate group {val}");
                }
                candidates.push(val.clone());
            }
            "--hide-block" => names.push(val.strip_prefix("minecraft:").unwrap_or(val).to_owned()),
            "--hide-region" => {
                let mut halves = val.split(':');
                let parse = |s: &str| -> Result<[i32; 3]> {
                    let v: Vec<i32> = s
                        .split(',')
                        .map(str::parse)
                        .collect::<std::result::Result<_, _>>()?;
                    if v.len() != 3 {
                        bail!("region endpoint needs x,y,z");
                    }
                    Ok([v[0], v[1], v[2]])
                };
                let lo = parse(halves.next().unwrap_or(""))?;
                let hi = parse(
                    halves
                        .next()
                        .ok_or_else(|| anyhow!("region needs min:max"))?,
                )?;
                if halves.next().is_some() {
                    bail!("region format is x1,y1,z1:x2,y2,z2");
                }
                regions.push((lo, hi));
            }
            _ => bail!("unknown option {flag}"),
        }
    }

    fs::create_dir_all(&out)?;
    let world = load(&input)?;
    if let Some(path) = &texture_path {
        init_textures(path, &world)?;
    }
    let scene = scene::scene_json(&world, &input.to_string_lossy())?;
    fs::write(out.join("scene.json"), scene)?;
    let mut imgs = Vec::new();
    for v in V {
        let im = render(&world, v, 960, 720);
        im.save(out.join(format!("{}.png", v.name)))?;
        imgs.push((v.name.to_string(), im));
    }
    let im = top(&world, 960, 720);
    im.save(out.join("top.png"))?;
    imgs.push(("top".into(), im));
    let upper = upper_cutaway_world(&world);
    let im = render(&upper, V[1], 960, 720);
    im.save(out.join("upper_cutaway.png"))?;
    imgs.push(("upper_cutaway".into(), im));
    let miny = world.keys().map(|p| p.1).min().unwrap_or(0);
    let maxy = world.keys().map(|p| p.1).max().unwrap_or(miny);
    let minz = world.keys().map(|p| p.2).min().unwrap_or(0);
    let maxz = world.keys().map(|p| p.2).max().unwrap_or(minz);
    let zcut = (minz + maxz) / 2;
    let front: schematic::World = world
        .iter()
        .filter(|((_, _, z), _)| *z <= zcut)
        .map(|(p, c)| (*p, c.clone()))
        .collect();
    let im = render(&front, V[2], 960, 720);
    im.save(out.join("front_cutaway.png"))?;
    imgs.push(("front_cutaway".into(), im));
    if !candidates.is_empty() || !names.is_empty() || !regions.is_empty() {
        let min = [0, 1, 2].map(|j| world.keys().map(|p| [p.0, p.1, p.2][j]).min().unwrap_or(0));
        let max = [0, 1, 2].map(|j| world.keys().map(|p| [p.0, p.1, p.2][j]).max().unwrap_or(0));
        let selected: schematic::World = world
            .iter()
            .filter(|(&(x, y, z), c)| {
                let n = c
                    .state
                    .name
                    .strip_prefix("minecraft:")
                    .unwrap_or(&c.state.name);
                let mut gs = Vec::new();
                if y >= min[1] + (max[1] - min[1]) * 2 / 3
                    && (n.ends_with("_stairs") || n.ends_with("_slab") || n.contains("roof"))
                {
                    gs.push("roof_candidate");
                }
                if y <= min[1] + (max[1] - min[1]) / 5
                    && (n.contains("planks")
                        || n.contains("stone")
                        || n.contains("log")
                        || n.contains("dirt"))
                {
                    gs.push("floor_candidate");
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
                    gs.push("wall_candidate");
                }
                let group_hit = candidates.iter().any(|g| gs.contains(&g.as_str()));
                let name_hit = names.iter().any(|q| n == q);
                let region_hit = regions.iter().any(|(lo, hi)| {
                    (0..3).all(|j| {
                        [x, y, z][j] >= lo[j].min(hi[j]) && [x, y, z][j] <= lo[j].max(hi[j])
                    })
                });
                !(group_hit || name_hit || region_hit)
            })
            .map(|(p, c)| (*p, c.clone()))
            .collect();
        let im = render(&selected, V[1], 960, 720);
        im.save(out.join("selection_cutaway.png"))?;
        imgs.push(("selection_cutaway".into(), im));
    } else {
        let _ = fs::remove_file(out.join("selection_cutaway.png"));
    }
    let mut y = miny;
    while y <= maxy {
        let layer: schematic::World = world
            .iter()
            .filter(|((_, yy, _), _)| *yy == y)
            .map(|(p, c)| (*p, c.clone()))
            .collect();
        top(&layer, 960, 720).save(out.join(format!("layer_y{y:02}.png")))?;
        y += 3;
    }
    contact(&imgs).save(out.join("contact_sheet.png"))?;
    println!("Visual previews saved in {}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::*;
    use crate::model::*;
    use crate::nbt::*;
    use crate::render::*;
    use crate::scene::*;
    use crate::schematic::*;
    use image::{Rgba, RgbaImage};
    use std::collections::HashMap;
    use std::{env, fs};

    #[test]
    fn slab_is_half_height() {
        let s = State {
            name: "minecraft:spruce_slab".into(),
            props: HashMap::from([("type".into(), "bottom".into())]),
        };
        let (c, a) = color(&s);
        let cell = Cell {
            color: c,
            alpha: a,
            state: s,
        };
        let mut v = HashMap::new();
        shape(&mut v, (0, 0, 0), &cell, &HashMap::new());
        assert_eq!(v.len(), 32);
        assert!(v.keys().all(|p| p.1 < 2));
    }

    #[test]
    fn stair_is_six_microcells() {
        let s = State {
            name: "minecraft:dark_oak_stairs".into(),
            props: HashMap::from([
                ("facing".into(), "east".into()),
                ("half".into(), "bottom".into()),
            ]),
        };
        let (c, a) = color(&s);
        let cell = Cell {
            color: c,
            alpha: a,
            state: s,
        };
        let mut v = HashMap::new();
        shape(&mut v, (0, 0, 0), &cell, &HashMap::new());
        assert_eq!(v.len(), 48);
    }

    #[test]
    fn stair_corner_variants_change_footprint() {
        let count = |kind: &str| {
            let s = State {
                name: "minecraft:oak_stairs".into(),
                props: HashMap::from([
                    ("shape".into(), kind.into()),
                    ("facing".into(), "north".into()),
                    ("half".into(), "bottom".into()),
                ]),
            };
            let (c, a) = color(&s);
            let mut v = HashMap::new();
            shape(
                &mut v,
                (0, 0, 0),
                &Cell {
                    color: c,
                    alpha: a,
                    state: s,
                },
                &HashMap::new(),
            );
            v.len()
        };
        assert_eq!(count("straight"), 48);
        assert_eq!(count("outer_left"), 40);
        assert_eq!(count("inner_right"), 56);
    }

    #[test]
    fn blockstate_variant_selects_model_from_state_properties() {
        let root = env::temp_dir().join(format!("mcview-variants-{}", std::process::id()));
        let base = root.join("assets/minecraft");
        fs::create_dir_all(base.join("models/block")).unwrap();
        fs::create_dir_all(base.join("textures/block")).unwrap();
        fs::create_dir_all(base.join("blockstates")).unwrap();
        fs::write(base.join("blockstates/stone.json"), r#"{"variants":{"facing=north":{"model":"minecraft:block/north_model"},"facing=east":{"model":"minecraft:block/east_model"}}}"#).unwrap();
        for (model, tex, color) in [
            ("north_model", "north_tex", [200, 0, 0, 255]),
            ("east_model", "east_tex", [0, 0, 200, 255]),
        ] {
            fs::write(
                base.join(format!("models/block/{model}.json")),
                format!(r#"{{"textures":{{"all":"minecraft:block/{tex}"}}}}"#),
            )
            .unwrap();
            RgbaImage::from_pixel(2, 2, Rgba(color))
                .save(base.join(format!("textures/block/{tex}.png")))
                .unwrap();
        }
        let mk = |facing: &str| {
            let s = State {
                name: "minecraft:stone".into(),
                props: HashMap::from([("facing".into(), facing.into())]),
            };
            let (c, a) = color(&s);
            Cell {
                color: c,
                alpha: a,
                state: s,
            }
        };
        let north = mk("north");
        let east = mk("east");
        let w = HashMap::from([((0, 0, 0), north.clone()), ((1, 0, 0), east.clone())]);
        let loaded = load_textures(&root, &w).unwrap();
        assert_eq!(
            loaded[&state_key(&north.state)][0]
                .as_ref()
                .unwrap()
                .get_pixel(0, 0)[0],
            200
        );
        assert_eq!(
            loaded[&state_key(&east.state)][0]
                .as_ref()
                .unwrap()
                .get_pixel(0, 0)[2],
            200
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn texture_reference_aliases_resolve() {
        let refs = HashMap::from([
            ("particle".to_owned(), "#pane".to_owned()),
            ("pane".to_owned(), "minecraft:block/glass".to_owned()),
        ]);
        assert_eq!(
            resolve_texture(&["particle"], &refs).as_deref(),
            Some("glass")
        );
    }

    #[test]
    fn crop_and_campfire_shapes_are_not_solid_cubes() {
        for (name, props, want) in [
            (
                "minecraft:wheat",
                HashMap::from([("age".to_owned(), "7".to_owned())]),
                48,
            ),
            (
                "minecraft:campfire",
                HashMap::from([("lit".to_owned(), "true".to_owned())]),
                56,
            ),
        ] {
            let s = State {
                name: name.into(),
                props,
            };
            let (c, a) = color(&s);
            let mut v = HashMap::new();
            shape(
                &mut v,
                (0, 0, 0),
                &Cell {
                    color: c,
                    alpha: a,
                    state: s,
                },
                &HashMap::new(),
            );
            assert_eq!(v.len(), want);
        }
    }

    #[test]
    fn texture_loader_resolves_per_face_model_textures() {
        let root = env::temp_dir().join(format!("mcview-textures-{}", std::process::id()));
        let base = root.join("assets/minecraft");
        fs::create_dir_all(base.join("models/block")).unwrap();
        fs::create_dir_all(base.join("textures/block")).unwrap();
        fs::write(base.join("models/block/stone.json"), r#"{"textures":{"side":"minecraft:block/side_tex","top":"minecraft:block/top_tex","bottom":"minecraft:block/bottom_tex"}}"#).unwrap();
        for (name, color) in [
            ("side_tex", [200, 10, 10, 255]),
            ("top_tex", [10, 200, 10, 255]),
            ("bottom_tex", [10, 10, 200, 255]),
        ] {
            RgbaImage::from_pixel(2, 2, Rgba(color))
                .save(base.join(format!("textures/block/{name}.png")))
                .unwrap();
        }
        let s = State {
            name: "minecraft:stone".into(),
            props: HashMap::new(),
        };
        let (c, a) = color(&s);
        let world = HashMap::from([(
            (0, 0, 0),
            Cell {
                color: c,
                alpha: a,
                state: s,
            },
        )]);
        let loaded = load_textures(&root, &world).unwrap();
        let faces = loaded
            .get(&state_key(&world.values().next().unwrap().state))
            .unwrap();
        assert_eq!(faces[0].as_ref().unwrap().get_pixel(0, 0)[0], 200);
        assert_eq!(faces[2].as_ref().unwrap().get_pixel(0, 0)[1], 200);
        assert_eq!(faces[3].as_ref().unwrap().get_pixel(0, 0)[2], 200);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn diagnostics_flag_unsupported_sand_and_framed_opening() {
        let state = State {
            name: "minecraft:sand".into(),
            props: HashMap::new(),
        };
        let (c, a) = color(&state);
        let mut w = HashMap::new();
        w.insert(
            (1, 1, 1),
            Cell {
                color: c,
                alpha: a,
                state,
            },
        );
        let st = State {
            name: "minecraft:stone".into(),
            props: HashMap::new(),
        };
        let (sc, sa) = color(&st);
        for p in [(0, 0, 1), (0, 2, 1), (0, 1, 0), (0, 1, 2)] {
            w.insert(
                p,
                Cell {
                    color: sc,
                    alpha: sa,
                    state: st.clone(),
                },
            );
        }
        let d = diagnostics(&w, [0, 0, 0], [2, 3, 2]);
        assert!(d
            .iter()
            .any(|i| i.kind == "unsupported_gravity_block" && i.position == [1, 1, 1]));
        assert!(d
            .iter()
            .any(|i| i.kind == "facade_opening_candidate" && i.position == [0, 1, 1]));
    }

    #[test]
    fn face_uv_preserves_full_block_texture_edges() {
        assert_eq!(
            face_uv((0, 0, 0), (MICRO, MICRO, 0), (0, 0, -1)),
            (1.0, 0.0)
        );
        assert_eq!(
            face_uv((-MICRO, 0, 0), (0, MICRO, 0), (1, 0, 0)),
            (0.0, 0.0)
        );
    }

    #[test]
    fn supersampled_render_keeps_requested_dimensions() {
        let state = State {
            name: "minecraft:stone".into(),
            props: HashMap::new(),
        };
        let (c, a) = color(&state);
        let world = HashMap::from([(
            (0, 0, 0),
            Cell {
                color: c,
                alpha: a,
                state,
            },
        )]);
        let image = render(&world, V[0], 96, 72);
        assert_eq!((image.width(), image.height()), (96, 72));
    }

    #[test]
    fn sponge_palette_and_varint_data_load() {
        let root = Tag::Compound(HashMap::from([
            ("Width".into(), Tag::Short(3)),
            ("Height".into(), Tag::Short(1)),
            ("Length".into(), Tag::Short(1)),
            (
                "Palette".into(),
                Tag::Compound(HashMap::from([
                    ("minecraft:oak_log[axis=y]".into(), Tag::Int(0)),
                    ("minecraft:air".into(), Tag::Int(1)),
                ])),
            ),
            ("BlockData".into(), Tag::ByteArray(vec![0, 1, 0])),
        ]));
        let w = load_sponge(&root).unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w[&(0, 0, 0)].state.p("axis", ""), "y");
        assert_eq!(w[&(2, 0, 0)].state.name, "minecraft:oak_log");
    }

    #[test]
    fn scene_export_is_valid_json_and_has_bounds() {
        let s = State {
            name: "minecraft:stone".into(),
            props: HashMap::new(),
        };
        let (c, a) = color(&s);
        let w = HashMap::from([(
            (2, 3, 4),
            Cell {
                color: c,
                alpha: a,
                state: s,
            },
        )]);
        let json = scene_json(&w, "sample").unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["schema_version"], 1);
        assert_eq!(v["bounds"]["block_count"], 1);
        assert_eq!(v["blocks"][0]["position"], serde_json::json!([2, 3, 4]));
    }

    #[test]
    fn open_east_trapdoor_is_oriented_on_east_edge() {
        let s = State {
            name: "minecraft:spruce_trapdoor".into(),
            props: HashMap::from([
                ("open".into(), "true".into()),
                ("facing".into(), "east".into()),
            ]),
        };
        let (c, a) = color(&s);
        let mut v = HashMap::new();
        shape(
            &mut v,
            (0, 0, 0),
            &Cell {
                color: c,
                alpha: a,
                state: s,
            },
            &HashMap::new(),
        );
        assert_eq!(v.len(), 32);
        assert!(v.keys().all(|p| p.0 >= 2));
    }

    #[test]
    fn fence_infers_connection_to_adjacent_solid_block() {
        let fs = State {
            name: "minecraft:oak_fence".into(),
            props: HashMap::new(),
        };
        let st = State {
            name: "minecraft:stone".into(),
            props: HashMap::new(),
        };
        let (fc, fa) = color(&fs);
        let (sc, sa) = color(&st);
        let fence = Cell {
            color: fc,
            alpha: fa,
            state: fs,
        };
        let mut w = HashMap::new();
        w.insert((0, 0, 0), fence.clone());
        w.insert(
            (1, 0, 0),
            Cell {
                color: sc,
                alpha: sa,
                state: st,
            },
        );
        let mut v = HashMap::new();
        shape(&mut v, (0, 0, 0), &fence, &w);
        assert!(v.contains_key(&(2, 0, 2)));
    }
}
