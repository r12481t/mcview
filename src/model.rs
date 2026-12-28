//! Vanilla block model and texture loading.

use crate::schematic::{State, World};
use anyhow::{anyhow, bail, Result};
use image::RgbaImage;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

pub(crate) type FaceTextures = [Option<Arc<RgbaImage>>; 6];

pub(crate) static TEXTURES: OnceLock<HashMap<String, FaceTextures>> = OnceLock::new();

#[derive(Clone)]
pub(crate) struct ModelFace {
    pub(crate) verts: [(f32, f32, f32); 4],
    pub(crate) uv: [(f32, f32); 4],
    pub(crate) normal: (i32, i32, i32),
    pub(crate) texture: Option<Arc<RgbaImage>>,
}

pub(crate) static MODEL_GEOMETRY: OnceLock<HashMap<(i32, i32, i32), Vec<ModelFace>>> =
    OnceLock::new();

pub(crate) fn collect_model_data(
    id: &str,
    dir: &PathBuf,
    depth: u8,
    textures: &mut HashMap<String, String>,
) -> Vec<serde_json::Value> {
    if depth > 12 {
        return Vec::new();
    }
    let path = dir.join(format!("{id}.json"));
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Vec::new();
    };

    let inherited = if let Some(parent) = json.get("parent").and_then(|v| v.as_str()) {
        let parent = parent
            .strip_prefix("minecraft:block/")
            .unwrap_or(parent)
            .strip_prefix("block/")
            .unwrap_or(parent.strip_prefix("minecraft:block/").unwrap_or(parent));
        collect_model_data(parent, dir, depth + 1, textures)
    } else {
        Vec::new()
    };

    if let Some(map) = json.get("textures").and_then(|v| v.as_object()) {
        for (k, v) in map {
            if let Some(s) = v.as_str() {
                textures.insert(k.clone(), s.to_owned());
            } else if let Some(s) = v.get("sprite").and_then(|s| s.as_str()) {
                textures.insert(k.clone(), s.to_owned());
            }
        }
    }

    json.get("elements")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or(inherited)
}

pub(crate) fn build_model_faces(id: &str, models: &PathBuf, texdir: &PathBuf) -> Vec<ModelFace> {
    let mut refs = HashMap::new();
    let elements = collect_model_data(id, models, 0, &mut refs);
    let mut out = Vec::new();
    for el in elements {
        let Some(from) = el.get("from").and_then(|v| v.as_array()) else {
            continue;
        };
        let Some(to) = el.get("to").and_then(|v| v.as_array()) else {
            continue;
        };
        if from.len() != 3 || to.len() != 3 {
            continue;
        }
        let f = [
            from[0].as_f64().unwrap_or(0.) as f32 / 16.,
            from[1].as_f64().unwrap_or(0.) as f32 / 16.,
            from[2].as_f64().unwrap_or(0.) as f32 / 16.,
        ];
        let t = [
            to[0].as_f64().unwrap_or(16.) as f32 / 16.,
            to[1].as_f64().unwrap_or(16.) as f32 / 16.,
            to[2].as_f64().unwrap_or(16.) as f32 / 16.,
        ];
        let Some(faces) = el.get("faces").and_then(|v| v.as_object()) else {
            continue;
        };
        for (dir, face) in faces {
            let norm = match dir.as_str() {
                "east" => (1, 0, 0),
                "west" => (-1, 0, 0),
                "up" => (0, 1, 0),
                "down" => (0, -1, 0),
                "south" => (0, 0, 1),
                _ => (0, 0, -1),
            };
            let v = match dir.as_str() {
                "east" => [
                    (t[0], f[1], t[2]),
                    (t[0], f[1], f[2]),
                    (t[0], t[1], f[2]),
                    (t[0], t[1], t[2]),
                ],
                "west" => [
                    (f[0], f[1], f[2]),
                    (f[0], f[1], t[2]),
                    (f[0], t[1], t[2]),
                    (f[0], t[1], f[2]),
                ],
                "up" => [
                    (f[0], t[1], t[2]),
                    (f[0], t[1], f[2]),
                    (t[0], t[1], f[2]),
                    (t[0], t[1], t[2]),
                ],
                "down" => [
                    (f[0], f[1], f[2]),
                    (f[0], f[1], t[2]),
                    (t[0], f[1], t[2]),
                    (t[0], f[1], f[2]),
                ],
                "south" => [
                    (t[0], f[1], t[2]),
                    (f[0], f[1], t[2]),
                    (f[0], t[1], t[2]),
                    (t[0], t[1], t[2]),
                ],
                _ => [
                    (f[0], f[1], f[2]),
                    (t[0], f[1], f[2]),
                    (t[0], t[1], f[2]),
                    (f[0], t[1], f[2]),
                ],
            };
            let texref = face.get("texture").and_then(|v| v.as_str()).unwrap_or("");
            let texture = resolve_texture(&[texref.trim_start_matches('#')], &refs)
                .and_then(|name| image::open(texdir.join(format!("{name}.png"))).ok())
                .map(|im| Arc::new(im.to_rgba8()));
            let uvrect = face
                .get("uv")
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 4)
                .map(|a| {
                    [
                        a[0].as_f64().unwrap_or(0.) as f32 / 16.,
                        a[1].as_f64().unwrap_or(0.) as f32 / 16.,
                        a[2].as_f64().unwrap_or(16.) as f32 / 16.,
                        a[3].as_f64().unwrap_or(16.) as f32 / 16.,
                    ]
                })
                .unwrap_or([0., 0., 1., 1.]);
            let uv = [
                (uvrect[0], uvrect[3]),
                (uvrect[2], uvrect[3]),
                (uvrect[2], uvrect[1]),
                (uvrect[0], uvrect[1]),
            ];
            out.push(ModelFace {
                verts: v,
                uv,
                normal: norm,
                texture,
            });
        }
    }
    out
}

pub(crate) fn state_condition(v: &serde_json::Value, state: &State) -> bool {
    if let Some(o) = v.as_object() {
        o.iter().all(|(k, val)| {
            if k == "OR" {
                return val
                    .as_array()
                    .map(|a| a.iter().any(|x| state_condition(x, state)))
                    .unwrap_or(false);
            }
            if k == "AND" {
                return val
                    .as_array()
                    .map(|a| a.iter().all(|x| state_condition(x, state)))
                    .unwrap_or(false);
            }
            let actual = state.props.get(k).map(String::as_str).unwrap_or("");
            val.as_str()
                .map(|s| s.split('|').any(|x| x == actual))
                .or_else(|| {
                    val.as_array()
                        .map(|a| a.iter().any(|x| x.as_str() == Some(actual)))
                })
                .unwrap_or(false)
        })
    } else {
        true
    }
}

pub(crate) fn model_ids_for_state(state: &State, blockstates: &PathBuf) -> Vec<(String, i32, i32)> {
    let short = state.name.strip_prefix("minecraft:").unwrap_or(&state.name);
    let Ok(data) = fs::read(blockstates.join(format!("{short}.json"))) else {
        return vec![(
            if short == "chain" {
                "iron_chain".into()
            } else {
                short.into()
            },
            0,
            0,
        )];
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&data) else {
        return vec![(short.into(), 0, 0)];
    };
    if let Some(vars) = json.get("variants").and_then(|v| v.as_object()) {
        let mut candidates: Vec<(usize, &serde_json::Value)> = vars
            .iter()
            .filter_map(|(key, val)| {
                let cond: Vec<_> = key.split(',').filter_map(|p| p.split_once('=')).collect();
                cond.iter()
                    .all(|(k, v)| state.props.get(*k).map(String::as_str) == Some(*v))
                    .then_some((cond.len(), val))
            })
            .collect();
        candidates.sort_by_key(|(n, _)| *n);
        if let Some((_, v)) = candidates.pop() {
            let arr: Vec<&serde_json::Value> = v
                .as_array()
                .map(|a| a.iter().collect())
                .unwrap_or_else(|| vec![v]);
            return arr
                .into_iter()
                .filter_map(|x| {
                    x.get("model").and_then(|m| m.as_str()).map(|id| {
                        (
                            id.strip_prefix("minecraft:block/").unwrap_or(id).to_owned(),
                            x.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            x.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        )
                    })
                })
                .collect();
        }
        return vec![];
    }
    let mut ids = Vec::new();
    if let Some(parts) = json.get("multipart").and_then(|v| v.as_array()) {
        for part in parts {
            if part
                .get("when")
                .map(|c| state_condition(c, state))
                .unwrap_or(true)
            {
                let apply = part.get("apply").unwrap_or(part);
                let arr: Vec<&serde_json::Value> = apply
                    .as_array()
                    .map(|a| a.iter().collect())
                    .unwrap_or_else(|| vec![apply]);
                for item in arr {
                    if let Some(id) = item.get("model").and_then(|m| m.as_str()) {
                        ids.push((
                            id.strip_prefix("minecraft:block/").unwrap_or(id).to_owned(),
                            item.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            item.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        ));
                    }
                }
            }
        }
    }
    if ids.is_empty() {
        vec![(short.into(), 0, 0)]
    } else {
        ids
    }
}

pub(crate) fn connected_neighbor(a: &State, b: &State, dir: &str) -> bool {
    let an = a.name.strip_prefix("minecraft:").unwrap_or(&a.name);
    let bn = b.name.strip_prefix("minecraft:").unwrap_or(&b.name);
    let pane = an.ends_with("_pane");
    let fence = an.ends_with("_fence") && !an.ends_with("_fence_gate");
    if pane {
        bn.ends_with("_pane")
            || bn.ends_with("_glass")
            || matches!(bn, "glass" | "tinted_glass")
            || (!bn.contains("fence")
                && !bn.contains("wall")
                && !bn.ends_with("_door")
                && !bn.ends_with("_trapdoor")
                && !bn.ends_with("_leaves")
                && !bn.ends_with("_stairs")
                && !bn.ends_with("_slab")
                && !bn.ends_with("_carpet")
                && !bn.ends_with("_flower")
                && !bn.ends_with("_grass")
                && !bn.ends_with("_torch")
                && !bn.ends_with("_sign")
                && !bn.ends_with("_button")
                && !bn.ends_with("_pressure_plate")
                && !bn.ends_with("_pane")
                && !bn.ends_with("_glass")
                && bn != "air")
    } else if fence {
        bn.ends_with("_fence")
            || bn.ends_with("_wall")
            || bn.ends_with("_fence_gate") && {
                let f = b.p("facing", "");
                (dir == "north" || dir == "south") && matches!(f, "north" | "south")
                    || (dir == "east" || dir == "west") && matches!(f, "east" | "west")
            }
            || (!bn.contains("fence")
                && !bn.contains("wall")
                && !bn.ends_with("_pane")
                && !bn.ends_with("_door")
                && !bn.ends_with("_trapdoor")
                && !bn.ends_with("_leaves")
                && !bn.ends_with("_stairs")
                && !bn.ends_with("_slab")
                && !bn.ends_with("_carpet")
                && !bn.ends_with("_flower")
                && !bn.ends_with("_grass")
                && !bn.ends_with("_torch")
                && !bn.ends_with("_sign")
                && !bn.ends_with("_button")
                && !bn.ends_with("_pressure_plate")
                && bn != "air")
    } else {
        false
    }
}

pub(crate) fn load_model_geometry(
    path: &PathBuf,
    world: &World,
) -> Result<HashMap<(i32, i32, i32), Vec<ModelFace>>> {
    let mc = if path.join("assets/minecraft").is_dir() {
        path.join("assets/minecraft")
    } else if path.join("minecraft").is_dir() {
        path.join("minecraft")
    } else {
        path.clone()
    };
    let models = mc.join("models/block");
    let texdir = mc.join("textures/block");
    let states = mc.join("blockstates");
    let mut map = HashMap::new();
    for (&cpos, c) in world {
        if map.contains_key(&cpos) {
            continue;
        }
        let mut effective = c.state.clone();
        let n = c
            .state
            .name
            .strip_prefix("minecraft:")
            .unwrap_or(&c.state.name);
        if n.ends_with("_pane") || n.ends_with("_fence") {
            for (dir, delta) in [
                ("north", (0, 0, -1)),
                ("south", (0, 0, 1)),
                ("west", (-1, 0, 0)),
                ("east", (1, 0, 0)),
            ] {
                let neighbor = world.get(&(cpos.0 + delta.0, cpos.1 + delta.1, cpos.2 + delta.2));
                effective.props.insert(
                    dir.to_owned(),
                    neighbor
                        .map(|v| connected_neighbor(&c.state, &v.state, dir))
                        .unwrap_or(false)
                        .to_string(),
                );
            }
        }
        let faces = model_ids_for_state(&effective, &states)
            .iter()
            .flat_map(|(id, rx, ry)| {
                build_model_faces(id, &models, &texdir)
                    .into_iter()
                    .map(|mut face| {
                        if n.ends_with("_pane")
                            || n.ends_with("_fence")
                            || n.ends_with("_stairs")
                            || n.ends_with("_door")
                            || n.ends_with("_bed")
                        {
                            for _ in 0..((*ry / 90).rem_euclid(4)) {
                                for v in &mut face.verts {
                                    let x = v.0 - 0.5;
                                    let z = v.2 - 0.5;
                                    v.0 = 0.5 - z;
                                    v.2 = 0.5 + x;
                                }
                                let (nx, ny, nz) = face.normal;
                                face.normal = (-nz, ny, nx);
                            }
                        }
                        for _ in 0..((*rx / 90).rem_euclid(4)) {
                            for v in &mut face.verts {
                                let y = v.1 - 0.5;
                                let z = v.2 - 0.5;
                                v.1 = 0.5 - z;
                                v.2 = 0.5 + y;
                            }
                            let (nx, ny, nz) = face.normal;
                            face.normal = (nx, -nz, ny);
                        }
                        face
                    })
            })
            .collect();
        map.insert(cpos, faces);
    }
    Ok(map)
}

pub(crate) fn state_key(s: &State) -> String {
    let mut p: Vec<_> = s.props.iter().collect();
    p.sort_by_key(|(k, _)| *k);
    format!(
        "{}[{}]",
        s.name,
        p.iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(",")
    )
}

pub(crate) fn model_for_state(state: &State, blockstates: &PathBuf) -> Option<String> {
    let short = state.name.strip_prefix("minecraft:").unwrap_or(&state.name);
    let path = blockstates.join(format!("{short}.json"));
    let data = fs::read(path).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&data).ok()?;
    if let Some(variants) = json.get("variants").and_then(|v| v.as_object()) {
        let mut matches = Vec::new();
        for (key, value) in variants {
            let conditions: Vec<_> = key
                .split(',')
                .filter_map(|pair| pair.split_once('='))
                .collect();
            if conditions
                .iter()
                .all(|(k, v)| state.props.get(*k).map(String::as_str) == Some(*v))
            {
                let count = conditions.len();
                let selected = value.as_array().and_then(|a| a.first()).unwrap_or(value);
                if let Some(id) = selected.get("model").and_then(|v| v.as_str()) {
                    matches.push((count, id.to_owned()));
                }
            }
        }
        matches.sort_by_key(|(n, _)| *n);
        return matches.pop().map(|(_, id)| {
            id.strip_prefix("minecraft:block/")
                .unwrap_or(&id)
                .to_owned()
        });
    }
    if let Some(parts) = json.get("multipart").and_then(|v| v.as_array()) {
        for part in parts {
            let applies = part
                .get("when")
                .and_then(|v| v.as_object())
                .map(|conds| {
                    conds.iter().all(|(k, v)| {
                        let actual = state.props.get(k).map(String::as_str).unwrap_or("");
                        v.as_str()
                            .map(|s| s.split('|').any(|x| x == actual))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(true);
            if applies {
                let apply = part.get("apply").unwrap_or(part);
                let selected = apply.as_array().and_then(|a| a.first()).unwrap_or(apply);
                if let Some(id) = selected.get("model").and_then(|v| v.as_str()) {
                    return Some(id.strip_prefix("minecraft:block/").unwrap_or(id).to_owned());
                }
            }
        }
    }
    None
}

pub(crate) fn model_textures(
    id: &str,
    dir: &PathBuf,
    out: &mut HashMap<String, String>,
    depth: u8,
) {
    if depth > 12 {
        return;
    }
    let path = dir.join(format!("{id}.json"));
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    if let Some(parent) = json.get("parent").and_then(|v| v.as_str()) {
        let parent = parent
            .strip_prefix("minecraft:block/")
            .unwrap_or(parent)
            .strip_prefix("block/")
            .unwrap_or(parent.strip_prefix("minecraft:block/").unwrap_or(parent));
        model_textures(parent, dir, out, depth + 1);
    }
    if let Some(map) = json.get("textures").and_then(|v| v.as_object()) {
        for (k, v) in map {
            if let Some(s) = v.as_str() {
                out.insert(k.clone(), s.to_owned());
            } else if let Some(s) = v.get("sprite").and_then(|s| s.as_str()) {
                out.insert(k.clone(), s.to_owned());
            }
        }
    }
}

pub(crate) fn resolve_texture(keys: &[&str], refs: &HashMap<String, String>) -> Option<String> {
    for key in keys {
        let Some(raw) = refs.get(*key) else {
            continue;
        };
        let mut value = raw.as_str();
        for _ in 0..12 {
            if let Some(next) = value.strip_prefix('#') {
                if let Some(v) = refs.get(next) {
                    value = v;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if value.starts_with('#') {
            continue;
        }
        let value = value.strip_prefix("minecraft:block/").unwrap_or(value);
        let value = value.strip_prefix("block/").unwrap_or(value);
        return Some(value.to_owned());
    }
    None
}

pub(crate) fn load_textures(
    path: &PathBuf,
    world: &World,
) -> Result<HashMap<String, FaceTextures>> {
    let mc = if path.join("assets/minecraft").is_dir() {
        path.join("assets/minecraft")
    } else if path.join("minecraft").is_dir() {
        path.join("minecraft")
    } else {
        path.clone()
    };
    let models = mc.join("models/block");
    let texdir = mc.join("textures/block");
    let blockstates = mc.join("blockstates");
    if !models.is_dir() || !texdir.is_dir() {
        bail!("assets path must contain assets/minecraft/models/block and textures/block");
    }
    let mut result = HashMap::new();
    for c in world.values() {
        let key = state_key(&c.state);
        if result.contains_key(&key) {
            continue;
        }
        let short = c
            .state
            .name
            .strip_prefix("minecraft:")
            .unwrap_or(&c.state.name);
        let fallback_tex = if short == "chain" {
            "iron_chain".to_owned()
        } else if short == "glass_pane" {
            "glass".to_owned()
        } else if let Some(base) = short.strip_suffix("_carpet") {
            format!("{base}_wool")
        } else if let Some(base) = short.strip_suffix("_wall") {
            format!("{base}s")
        } else {
            short.to_owned()
        };
        let model = model_for_state(&c.state, &blockstates).unwrap_or_else(|| {
            if short == "chain" {
                "iron_chain".to_owned()
            } else {
                short.to_owned()
            }
        });
        let mut refs = HashMap::new();
        model_textures(&model, &models, &mut refs, 0);
        match short {
            "glass_pane" => {
                refs.insert("pane".into(), "minecraft:block/glass".into());
                refs.insert("edge".into(), "minecraft:block/glass_pane_top".into());
            }
            "gray_carpet" => {
                refs.insert("wool".into(), "minecraft:block/gray_wool".into());
            }
            "chain" => {
                refs.insert("all".into(), "minecraft:block/iron_chain".into());
            }
            _ => {}
        }
        let resolve = |keys: &[&str]| resolve_texture(keys, &refs);
        let side = if short.ends_with("_door") {
            let part = if c.state.p("half", "lower") == "upper" {
                "top"
            } else {
                "bottom"
            };
            resolve(&[part, "side", "all", "texture"])
        } else {
            resolve(&[
                "side", "all", "texture", "lit_log", "log", "lantern", "crop", "cross", "plant",
                "particle", "pane", "edge", "wall", "wool", "end", "top", "bottom", "fire",
            ])
        }
        .or_else(|| Some(fallback_tex.clone()));
        let top = resolve(&[
            "top", "end", "fire", "particle", "edge", "pane", "wall", "wool", "all", "side",
            "lit_log", "lantern", "crop", "cross", "plant", "texture", "bottom",
        ])
        .or_else(|| side.clone());
        let bottom = resolve(&[
            "bottom", "end", "all", "side", "lit_log", "lantern", "crop", "cross", "plant",
            "particle", "texture",
        ])
        .or_else(|| side.clone());
        let names = [
            side.clone(),
            side.clone(),
            top,
            bottom,
            side.clone(),
            side.clone(),
        ];
        let mut faces: FaceTextures = std::array::from_fn(|_| None);
        for i in 0..6 {
            if let Some(name) = &names[i] {
                let file = texdir.join(format!("{name}.png"));
                if let Ok(img) = image::open(file) {
                    faces[i] = Some(Arc::new(img.to_rgba8()));
                }
            }
        }
        result.insert(key, faces);
    }
    Ok(result)
}

pub(crate) fn init_textures(path: &PathBuf, world: &World) -> Result<()> {
    let set = load_textures(path, world)?;
    let geometry = load_model_geometry(path, world)?;
    MODEL_GEOMETRY
        .set(geometry)
        .map_err(|_| anyhow!("model geometry cache was already initialized"))?;
    let mut missing = std::collections::BTreeSet::new();
    for c in world.values() {
        if set
            .get(&state_key(&c.state))
            .map(|f| f.iter().all(Option::is_none))
            .unwrap_or(true)
        {
            missing.insert(c.state.name.clone());
        }
    }
    if !missing.is_empty() {
        eprintln!(
            "mcview: no model texture mapping for: {}",
            missing.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    TEXTURES
        .set(set)
        .map_err(|_| anyhow!("texture cache was already initialized"))
}
