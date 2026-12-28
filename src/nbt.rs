//! Minimal NBT (Named Binary Tag) reader for Minecraft schematic files.

use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;
use std::io::{Cursor, Read};

/// Maximum decompressed schematic size accepted by mcview.
pub(crate) const MAX_NBT: usize = 512 * 1024 * 1024;

/// Maximum number of blocks in a schematic preview.
pub(crate) const MAX_VOLUME: usize = 4_000_000;

#[allow(dead_code)]
pub(crate) enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(Vec<Tag>),
    Compound(HashMap<String, Tag>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

pub(crate) struct Nbt<'a> {
    r: Cursor<&'a [u8]>,
}

impl<'a> Nbt<'a> {
    pub(crate) fn new(b: &'a [u8]) -> Self {
        Self { r: Cursor::new(b) }
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        let mut b = [0];
        self.r.read_exact(&mut b)?;
        Ok(b[0])
    }

    pub(crate) fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    pub(crate) fn i16(&mut self) -> Result<i16> {
        let mut b = [0; 2];
        self.r.read_exact(&mut b)?;
        Ok(i16::from_be_bytes(b))
    }

    pub(crate) fn i32(&mut self) -> Result<i32> {
        let mut b = [0; 4];
        self.r.read_exact(&mut b)?;
        Ok(i32::from_be_bytes(b))
    }

    pub(crate) fn i64(&mut self) -> Result<i64> {
        let mut b = [0; 8];
        self.r.read_exact(&mut b)?;
        Ok(i64::from_be_bytes(b))
    }

    pub(crate) fn string(&mut self) -> Result<String> {
        let n = self.i16()? as usize;
        if n > 1_000_000 {
            bail!("NBT string too long");
        }
        let mut b = vec![0; n];
        self.r.read_exact(&mut b)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }

    pub(crate) fn len(&mut self) -> Result<usize> {
        let n = self.i32()?;
        if n < 0 || n as usize > MAX_VOLUME * 64 {
            bail!("invalid NBT collection length {n}");
        }
        Ok(n as usize)
    }

    pub(crate) fn payload(&mut self, id: u8, depth: u8) -> Result<Tag> {
        if depth > 64 {
            bail!("NBT nesting limit");
        }
        Ok(match id {
            1 => Tag::Byte(self.i8()?),
            2 => Tag::Short(self.i16()?),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let n = self.len()?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.i8()?);
                }
                Tag::ByteArray(v)
            }
            8 => Tag::String(self.string()?),
            9 => {
                // A list is [child tag id][length], followed by `length` full
                // tags, each carrying its own type byte (and name for compounds).
                let _child = self.u8()?;
                let n = self.len()?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    let child = self.u8()?;
                    v.push(self.payload(child, depth + 1)?);
                }
                Tag::List(v)
            }
            10 => {
                let mut m = HashMap::new();
                loop {
                    let child = self.u8()?;
                    if child == 0 {
                        break;
                    }
                    let key = self.string()?;
                    m.insert(key, self.payload(child, depth + 1)?);
                }
                Tag::Compound(m)
            }
            11 => {
                let n = self.len()?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.i32()?);
                }
                Tag::IntArray(v)
            }
            12 => {
                let n = self.len()?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.i64()?);
                }
                Tag::LongArray(v)
            }
            _ => bail!("unknown NBT tag {id}"),
        })
    }

    pub(crate) fn root(mut self) -> Result<Tag> {
        if self.u8()? != 10 {
            bail!("root tag is not a compound");
        }
        let _ = self.string()?;
        self.payload(10, 0)
    }
}

pub(crate) fn comp(t: &Tag) -> Result<&HashMap<String, Tag>> {
    if let Tag::Compound(v) = t {
        Ok(v)
    } else {
        bail!("expected compound")
    }
}

pub(crate) fn get<'a>(m: &'a HashMap<String, Tag>, k: &str) -> Result<&'a Tag> {
    m.get(k).ok_or_else(|| anyhow!("missing field {k}"))
}

pub(crate) fn num(t: &Tag) -> Result<i32> {
    match t {
        Tag::Int(v) => Ok(*v),
        Tag::Short(v) => Ok(*v as i32),
        Tag::Byte(v) => Ok(*v as i32),
        Tag::Long(v) => Ok(*v as i32),
        _ => bail!("expected integer"),
    }
}

pub(crate) fn text(t: &Tag) -> Result<&str> {
    if let Tag::String(s) = t {
        Ok(s)
    } else {
        bail!("expected string")
    }
}

pub(crate) fn list(t: &Tag) -> Result<&[Tag]> {
    if let Tag::List(v) = t {
        Ok(v)
    } else {
        bail!("expected list")
    }
}

pub(crate) fn longs(t: &Tag) -> Result<&[i64]> {
    if let Tag::LongArray(v) = t {
        Ok(v)
    } else {
        bail!("expected long array")
    }
}

pub(crate) fn vec3(t: &Tag) -> Result<[i32; 3]> {
    let m = comp(t)?;
    Ok([num(get(m, "x")?)?, num(get(m, "y")?)?, num(get(m, "z")?)?])
}
