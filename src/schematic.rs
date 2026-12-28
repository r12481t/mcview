//! Schematic loading for Litematica `.litematic` and Sponge v1/v2 `.schem` files.

use crate::geometry::color;
use crate::nbt::{comp, get, list, longs, num, text, vec3, Nbt, Tag, MAX_NBT};
use anyhow::{anyhow, bail, Context, Result};
use flate2::read::GzDecoder;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) struct State {
    pub(crate) name: String,
    pub(crate) props: HashMap<String, String>,
}

impl State {
    pub(crate) fn p<'a>(&'a self, k: &str, d: &'a str) -> &'a str {
        self.props.get(k).map(String::as_str).unwrap_or(d)
    }

    pub(crate) fn air(&self) -> bool {
        matches!(
            self.name.as_str(),
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
        )
    }
}

#[derive(Clone)]
pub(crate) struct Cell {
    pub(crate) color: [u8; 3],
    pub(crate) alpha: u8,
    pub(crate) state: State,
}

pub(crate) type World = HashMap<(i32, i32, i32), Cell>;

pub(crate) fn parse_palette_state(raw: &str) -> State {
    let mut name = raw;
    let mut props = HashMap::new();
    if let Some(open) = raw.find('[') {
        name = &raw[..open];
        if let Some(body) = raw.get(open + 1..raw.rfind(']').unwrap_or(raw.len())) {
            for pair in body.split(',') {
                if let Some((k, v)) = pair.split_once('=') {
                    props.insert(k.to_owned(), v.to_owned());
                }
            }
        }
    }
    State {
        name: name.to_owned(),
        props,
    }
}

pub(crate) fn load_sponge(root: &Tag) -> Result<World> {
    let r = comp(root)?;
    let width = num(get(r, "Width")?)? as u16 as usize;
    let height = num(get(r, "Height")?)? as u16 as usize;
    let length = num(get(r, "Length")?)? as u16 as usize;
    let volume = width
        .checked_mul(height)
        .and_then(|v| v.checked_mul(length))
        .ok_or_else(|| anyhow!("schematic volume overflow"))?;
    if volume == 0 || volume > crate::nbt::MAX_VOLUME {
        bail!("Sponge schematic exceeds preview size limit");
    }
    let pal = comp(get(r, "Palette")?)?;
    let mut states = vec![None; pal.len()];
    for (raw, idtag) in pal {
        let id = num(idtag)?;
        if id < 0 || id as usize >= states.len() {
            bail!("invalid Sponge palette id {id}");
        }
        states[id as usize] = Some(parse_palette_state(raw));
    }
    if states.iter().any(Option::is_none) {
        bail!("Sponge palette ids must be contiguous from zero");
    }
    let Tag::ByteArray(bytes) = get(r, "BlockData")? else {
        bail!("Sponge BlockData must be a byte array");
    };
    let mut indices = Vec::with_capacity(volume);
    let (mut cursor, mut val, mut shift) = (0usize, 0u32, 0u32);
    while indices.len() < volume {
        let b = *bytes
            .get(cursor)
            .ok_or_else(|| anyhow!("truncated Sponge BlockData varint stream"))?
            as u8;
        cursor += 1;
        val |= ((b & 0x7f) as u32)
            .checked_shl(shift)
            .ok_or_else(|| anyhow!("invalid Sponge varint"))?;
        if b & 0x80 == 0 {
            indices.push(val as usize);
            val = 0;
            shift = 0;
        } else {
            shift += 7;
            if shift >= 35 {
                bail!("Sponge varint exceeds 32 bits");
            }
        }
    }
    let mut world = World::new();
    for (i, index) in indices.into_iter().enumerate() {
        let s = states
            .get(index)
            .and_then(Option::as_ref)
            .ok_or_else(|| anyhow!("Sponge palette index out of range"))?;
        if s.air() {
            continue;
        }
        let x = (i % width) as i32;
        let z = ((i / width) % length) as i32;
        let y = (i / (width * length)) as i32;
        let (c, a) = color(s);
        world.insert(
            (x, y, z),
            Cell {
                color: c,
                alpha: a,
                state: s.clone(),
            },
        );
    }
    if world.is_empty() {
        bail!("no non-air blocks");
    }
    Ok(world)
}

pub(crate) fn load(path: &PathBuf) -> Result<World> {
    let f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut gz = GzDecoder::new(f);
    let mut bytes = Vec::new();
    gz.by_ref()
        .take(MAX_NBT as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_NBT {
        bail!("schematic exceeds decompressed limit");
    }
    let root = Nbt::new(&bytes).root()?;
    if comp(&root)?.contains_key("Palette") {
        return load_sponge(&root);
    }
    let regions = comp(get(comp(&root)?, "Regions")?)?;
    let mut world = World::new();

    for (name, rt) in regions {
        let r = comp(rt)?;
        let p = vec3(get(r, "Position")?)?;
        let sz = vec3(get(r, "Size")?)?;
        let d = [sz[0].abs(), sz[1].abs(), sz[2].abs()];
        if d.iter().any(|v| *v == 0) {
            continue;
        }
        let volume = (d[0] as usize)
            .checked_mul(d[1] as usize)
            .and_then(|v| v.checked_mul(d[2] as usize))
            .ok_or_else(|| anyhow!("region volume overflow"))?;
        if volume > crate::nbt::MAX_VOLUME {
            bail!("region {name} exceeds preview size limit");
        }
        let origin = [
            p[0] + if sz[0] < 0 { sz[0] + 1 } else { 0 },
            p[1] + if sz[1] < 0 { sz[1] + 1 } else { 0 },
            p[2] + if sz[2] < 0 { sz[2] + 1 } else { 0 },
        ];

        let mut pal = Vec::new();
        for e in list(get(r, "BlockStatePalette")?)? {
            let m = comp(e)?;
            let n = text(get(m, "Name")?)?.to_owned();
            let mut props = HashMap::new();
            if let Some(v) = m.get("Properties") {
                for (k, v) in comp(v)? {
                    props.insert(k.clone(), text(v)?.to_owned());
                }
            }
            pal.push(State { name: n, props });
        }
        if pal.is_empty() {
            bail!("empty palette");
        }
        let bs = longs(get(r, "BlockStates")?)?;
        let bits = (usize::BITS - (pal.len() - 1).leading_zeros()).max(2) as usize;
        let need = (volume * bits + 63) / 64;
        if bs.len() < need {
            bail!("short BlockStates array");
        }
        let words: Vec<u64> = bs.iter().map(|v| *v as u64).collect();
        let mask = (1u64 << bits) - 1;

        for i in 0..volume {
            let off = i * bits;
            let wi = off / 64;
            let shift = off % 64;
            let mut v = words[wi] >> shift;
            if shift + bits > 64 {
                v |= words.get(wi + 1).copied().unwrap_or(0) << (64 - shift);
            }
            let s = pal
                .get((v & mask) as usize)
                .ok_or_else(|| anyhow!("palette index out of range"))?;
            let x = (i % d[0] as usize) as i32;
            let z = ((i / d[0] as usize) % d[2] as usize) as i32;
            let y = (i / (d[0] as usize * d[2] as usize)) as i32;
            let pos = (origin[0] + x, origin[1] + y, origin[2] + z);
            if s.air() {
                world.remove(&pos);
            } else {
                let (c, a) = color(s);
                world.insert(
                    pos,
                    Cell {
                        color: c,
                        alpha: a,
                        state: s.clone(),
                    },
                );
            }
        }
    }
    if world.is_empty() {
        bail!("no non-air blocks");
    }
    Ok(world)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    // ---- tiny in-memory NBT writer used to build fixture schematics ----

    fn w_u8(v: u8, out: &mut Vec<u8>) {
        out.push(v);
    }

    fn w_i16(v: i16, out: &mut Vec<u8>) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    fn w_i32(v: i32, out: &mut Vec<u8>) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    fn w_i64(v: i64, out: &mut Vec<u8>) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    fn w_str(s: &str, out: &mut Vec<u8>) {
        w_i16(s.len() as i16, out);
        out.extend_from_slice(s.as_bytes());
    }

    fn w_payload(id: u8, data: &[u8], out: &mut Vec<u8>) {
        w_u8(id, out);
        out.extend_from_slice(data);
    }

    fn w_compound(entries: &[(String, u8, Vec<u8>)], out: &mut Vec<u8>) {
        for (key, id, data) in entries {
            w_payload(*id, &w_str_bytes(key), out);
            out.extend_from_slice(data);
        }
        w_u8(0, out);
    }

    fn w_str_bytes(s: &str) -> Vec<u8> {
        let mut b = Vec::new();
        w_str(s, &mut b);
        b
    }

    fn gz_write(bytes: &[u8]) -> Vec<u8> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(bytes).unwrap();
        enc.finish().unwrap()
    }

    fn vec3_compound(x: i32, y: i32, z: i32) -> Vec<u8> {
        let mut v = Vec::new();
        w_compound(
            &[
                ("x".into(), 3, w_i32_vec(x)),
                ("y".into(), 3, w_i32_vec(y)),
                ("z".into(), 3, w_i32_vec(z)),
            ],
            &mut v,
        );
        v
    }

    fn w_i32_vec(v: i32) -> Vec<u8> {
        let mut b = Vec::new();
        w_i32(v, &mut b);
        b
    }

    fn long_array(values: &[u64]) -> Vec<u8> {
        let mut v = Vec::new();
        w_i32(values.len() as i32, &mut v);
        for x in values {
            w_i64(*x as i64, &mut v);
        }
        v
    }

    fn litematic_bytes(
        blocks: &[((i32, i32, i32), &str)],
        size: (i32, i32, i32),
        palette: &[&str],
    ) -> Vec<u8> {
        // Pack block indices with the same bit width rule as load(): at least 2 bits.
        let bits = (usize::BITS - (palette.len() - 1).leading_zeros()).max(2) as usize;
        let volume = (size.0.abs() as usize) * (size.1.abs() as usize) * (size.2.abs() as usize);
        let mut words = vec![0u64; (volume * bits + 63) / 64];
        for (i, ((x, y, z), name)) in blocks.iter().enumerate() {
            let idx = palette.iter().position(|p| *p == *name).unwrap_or(0);
            let _ = (x, y, z);
            let off = i * bits;
            let wi = off / 64;
            let shift = off % 64;
            words[wi] |= (idx as u64 & ((1u64 << bits) - 1)) << shift;
        }

        let mut entries: Vec<(String, u8, Vec<u8>)> = vec![
            ("Name".into(), 8, w_str_bytes("build")),
            ("Position".into(), 10, vec3_compound(0, 0, 0)),
            ("Size".into(), 10, vec3_compound(size.0, size.1, size.2)),
        ];
        let mut palette_list = Vec::new();
        w_u8(10, &mut palette_list);
        w_i32(palette.len() as i32, &mut palette_list);
        for p in palette {
            let mut entry = Vec::new();
            w_payload(8, &w_str_bytes("Name"), &mut entry);
            entry.extend_from_slice(&w_str_bytes(p));
            w_u8(0, &mut entry);
            let mut item = Vec::new();
            w_payload(10, &entry, &mut item);
            palette_list.extend_from_slice(&item);
        }
        entries.push(("BlockStatePalette".into(), 9, palette_list));
        entries.push(("BlockStates".into(), 12, long_array(&words)));
        let mut region = Vec::new();
        w_compound(&entries, &mut region);

        let mut regions = Vec::new();
        w_payload(10, &w_str_bytes("build"), &mut regions);
        regions.extend_from_slice(&region);
        w_u8(0, &mut regions);

        let mut root = vec![10u8];
        w_str("", &mut root);
        w_compound(&[("Regions".into(), 10, regions)], &mut root);
        root
    }

    fn sponge_bytes(
        width: i32,
        height: i32,
        length: i32,
        palette: &[(&str, i32)],
        block_data: &[u8],
    ) -> Vec<u8> {
        let mut pal = Vec::new();
        for (name, id) in palette {
            let mut e = Vec::new();
            w_payload(3, &w_str_bytes(name), &mut e);
            e.extend_from_slice(&w_i32_vec(*id));
            pal.extend_from_slice(&e);
        }
        w_u8(0, &mut pal);
        let mut root = vec![10u8];
        w_str("", &mut root);
        w_compound(
            &[
                ("Width".into(), 2, w_i16_vec(width)),
                ("Height".into(), 2, w_i16_vec(height)),
                ("Length".into(), 2, w_i16_vec(length)),
                ("Palette".into(), 10, pal),
                ("BlockData".into(), 7, {
                    let mut v = Vec::new();
                    w_i32(block_data.len() as i32, &mut v);
                    v.extend_from_slice(block_data);
                    v
                }),
            ],
            &mut root,
        );
        root
    }

    fn w_i16_vec(v: i32) -> Vec<u8> {
        let mut b = Vec::new();
        w_i16(v as i16, &mut b);
        b
    }

    fn write_temp(name: &str, data: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mcview-loader-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, data).unwrap();
        path
    }

    #[test]
    fn litematic_round_trip_loads_stone_block() {
        let raw = litematic_bytes(
            &[((0, 0, 0), "minecraft:stone")],
            (1, 1, 1),
            &["minecraft:stone", "minecraft:air"],
        );
        let path = write_temp("build.litematic", &gz_write(&raw));
        let world = load(&path).unwrap();
        assert_eq!(world.len(), 1);
        let cell = world.get(&(0, 0, 0)).unwrap();
        assert_eq!(cell.state.name, "minecraft:stone");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn litematic_packed_indices_map_to_correct_positions() {
        // 2x1x1 region: stone at (0,0,0), air at (1,0,0); only stone should load.
        let raw = litematic_bytes(
            &[((0, 0, 0), "minecraft:stone"), ((1, 0, 0), "minecraft:air")],
            (2, 1, 1),
            &["minecraft:stone", "minecraft:air"],
        );
        let path = write_temp("two.litematic", &gz_write(&raw));
        let world = load(&path).unwrap();
        assert_eq!(world.len(), 1);
        assert!(world.contains_key(&(0, 0, 0)));
        assert!(!world.contains_key(&(1, 0, 0)));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn sponge_round_trip_loads_stone_block() {
        // One block: varint stream for palette index 0 is a single 0x00 byte.
        let raw = sponge_bytes(
            1,
            1,
            1,
            &[("minecraft:stone", 0), ("minecraft:air", 1)],
            &[0],
        );
        let path = write_temp("build.schem", &gz_write(&raw));
        let world = load(&path).unwrap();
        assert_eq!(world.len(), 1);
        let cell = world.get(&(0, 0, 0)).unwrap();
        assert_eq!(cell.state.name, "minecraft:stone");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn sponge_multi_byte_varint_maps_positions() {
        // 2x1x1: index 0 then index 1 -> varint bytes 0x00 0x01.
        let raw = sponge_bytes(
            2,
            1,
            1,
            &[("minecraft:stone", 0), ("minecraft:air", 1)],
            &[0, 1],
        );
        let path = write_temp("two.schem", &gz_write(&raw));
        let world = load(&path).unwrap();
        assert_eq!(world.len(), 1);
        assert!(world.contains_key(&(0, 0, 0)));
        assert!(!world.contains_key(&(1, 0, 0)));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn empty_litematic_is_rejected() {
        let raw = litematic_bytes(&[], (1, 1, 1), &["minecraft:air"]);
        let path = write_temp("empty.litematic", &gz_write(&raw));
        assert!(load(&path).is_err());
        std::fs::remove_file(&path).ok();
    }
}
