//! Voxel and model-face rendering to RGBA images.

use crate::geometry::{shade, shape, MICRO};
use crate::model::{state_key, MODEL_GEOMETRY, TEXTURES};
use crate::schematic::World;
use image::{imageops, Rgba, RgbaImage};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) struct View {
    pub(crate) name: &'static str,
    pub(crate) yaw: f32,
    pub(crate) elev: f32,
}

pub(crate) const V: [View; 6] = [
    View {
        name: "front",
        yaw: 0.,
        elev: 0.1,
    },
    View {
        name: "front_left",
        yaw: -0.68,
        elev: 0.55,
    },
    View {
        name: "front_right",
        yaw: 0.68,
        elev: 0.55,
    },
    View {
        name: "rear",
        yaw: std::f32::consts::PI,
        elev: 0.18,
    },
    View {
        name: "left",
        yaw: -std::f32::consts::FRAC_PI_2,
        elev: 0.2,
    },
    View {
        name: "right",
        yaw: std::f32::consts::FRAC_PI_2,
        elev: 0.2,
    },
];

#[derive(Clone)]
struct Face {
    p: [(f32, f32); 4],
    d: [f32; 4],
    uv: [(f32, f32); 4],
    texture: Option<Arc<RgbaImage>>,
    avg: f32,
    c: [u8; 3],
    a: u8,
}

pub(crate) fn face_uv(
    origin: (i32, i32, i32),
    point: (i32, i32, i32),
    normal: (i32, i32, i32),
) -> (f32, f32) {
    let f = |n: i32, o: i32| (n - o) as f32 / MICRO as f32;
    if normal.0 != 0 {
        (f(point.2, origin.2), 1. - f(point.1, origin.1))
    } else if normal.1 != 0 {
        (f(point.0, origin.0), f(point.2, origin.2))
    } else {
        (f(point.0, origin.0), 1. - f(point.1, origin.1))
    }
}

fn project(x: f32, y: f32, z: f32, yaw: f32, elev: f32) -> (f32, f32, f32) {
    let (cy, sy, ce, se) = (yaw.cos(), yaw.sin(), elev.cos(), elev.sin());
    let u = x * cy - z * sy;
    let d = x * sy + z * cy;
    (u, -(y * ce + d * se), d * ce - y * se)
}

pub(crate) fn render(world: &World, v: View, w: u32, h: u32) -> RgbaImage {
    let aa = 2;
    let high = render_raw(world, v, w * aa, h * aa);
    imageops::resize(&high, w, h, imageops::FilterType::Lanczos3)
}

pub(crate) fn render_raw(world: &World, v: View, w: u32, h: u32) -> RgbaImage {
    let mut vox = HashMap::new();
    for (&p, c) in world {
        if MODEL_GEOMETRY
            .get()
            .and_then(|m| m.get(&p))
            .map(|f| !f.is_empty())
            .unwrap_or(false)
        {
            continue;
        }
        shape(&mut vox, p, c, world);
    }
    if vox.is_empty() {
        return RgbaImage::new(w, h);
    }
    let (cy, sy, ce, se) = (v.yaw.cos(), v.yaw.sin(), v.elev.cos(), v.elev.sin());

    let fs: [(i32, i32, i32, [(i32, i32, i32); 4], f32); 6] = [
        (1, 0, 0, [(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)], 0.82),
        (-1, 0, 0, [(0, 0, 1), (0, 1, 1), (0, 1, 0), (0, 0, 0)], 0.68),
        (0, 1, 0, [(0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0)], 1.12),
        (0, -1, 0, [(0, 0, 1), (0, 0, 0), (1, 0, 0), (1, 0, 1)], 0.5),
        (0, 0, 1, [(1, 0, 1), (1, 1, 1), (0, 1, 1), (0, 0, 1)], 0.76),
        (0, 0, -1, [(0, 0, 0), (0, 1, 0), (1, 1, 0), (1, 0, 0)], 0.92),
    ];
    let cam = (-sy * ce, se, -cy * ce);
    let mut faces = Vec::new();

    if let Some(meshes) = MODEL_GEOMETRY.get() {
        for (&(bx, by, bz), cell) in world {
            if let Some(mesh) = meshes.get(&(bx, by, bz)) {
                for face in mesh {
                    let (dx, dy, dz) = face.normal;
                    if dx as f32 * cam.0 + dy as f32 * cam.1 + dz as f32 * cam.2 <= 0.001 {
                        continue;
                    }
                    let mut p = [(0., 0.); 4];
                    let mut d = [0.; 4];
                    for i in 0..4 {
                        let (vx, vy, vz) = face.verts[i];
                        let pp = project(
                            bx as f32 + vx,
                            by as f32 + vy,
                            bz as f32 + vz,
                            v.yaw,
                            v.elev,
                        );
                        p[i] = (pp.0, pp.1);
                        d[i] = pp.2;
                    }
                    let k = match face.normal {
                        (1, 0, 0) => 0.82,
                        (-1, 0, 0) => 0.68,
                        (0, 1, 0) => 1.12,
                        (0, -1, 0) => 0.5,
                        (0, 0, 1) => 0.76,
                        _ => 0.92,
                    };
                    let texture = face.texture.clone();
                    let tint = if texture.is_some() {
                        shade([255; 3], k)
                    } else {
                        shade(cell.color, k)
                    };
                    faces.push(Face {
                        p,
                        d,
                        uv: face.uv,
                        texture,
                        avg: d.iter().sum::<f32>() / 4.,
                        c: tint,
                        a: cell.alpha,
                    });
                }
            }
        }
    }

    for (&(x, y, z), c) in &vox {
        for (fi, (dx, dy, dz, verts, k)) in fs.into_iter().enumerate() {
            if dx as f32 * cam.0 + dy as f32 * cam.1 + dz as f32 * cam.2 <= 0.001 {
                continue;
            }
            if vox
                .get(&(x + dx, y + dy, z + dz))
                .map(|n| n.alpha == 255)
                .unwrap_or(false)
            {
                continue;
            }
            let (mut p, mut d, mut uv, mut avg) = ([(0., 0.); 4], [0.; 4], [(0., 0.); 4], 0.);
            for (i, (vx, vy, vz)) in verts.iter().enumerate() {
                let gx = x + vx;
                let gy = y + vy;
                let gz = z + vz;
                let pp = project(
                    gx as f32 / MICRO as f32,
                    gy as f32 / MICRO as f32,
                    gz as f32 / MICRO as f32,
                    v.yaw,
                    v.elev,
                );
                p[i] = (pp.0, pp.1);
                d[i] = pp.2;
                let origin = (
                    x.div_euclid(MICRO) * MICRO,
                    y.div_euclid(MICRO) * MICRO,
                    z.div_euclid(MICRO) * MICRO,
                );
                uv[i] = face_uv(origin, (gx, gy, gz), (dx, dy, dz));
                avg += pp.2 / 4.;
            }
            let mut texture = TEXTURES
                .get()
                .and_then(|m| m.get(&state_key(&c.state)))
                .and_then(|arr| arr[fi].clone());
            if c.state.name.ends_with(":campfire")
                && c.state.p("lit", "true") == "true"
                && y.rem_euclid(MICRO) >= MICRO / 2
            {
                texture = TEXTURES
                    .get()
                    .and_then(|m| m.get(&state_key(&c.state)))
                    .and_then(|arr| arr[2].clone());
            }
            let tint = if texture.is_some() {
                let base = if c.state.name == "minecraft:water" {
                    c.color
                } else {
                    [255; 3]
                };
                shade(base, k)
            } else {
                shade(c.color, k)
            };
            faces.push(Face {
                p,
                d,
                uv,
                texture,
                avg,
                c: tint,
                a: c.alpha,
            });
        }
    }

    // Render opaque geometry first to establish the depth buffer, then transparent surfaces
    // from back to front so glass is composited over visible geometry without revealing occluded faces.
    faces.sort_by(|a, b| b.a.cmp(&a.a).then_with(|| b.avg.total_cmp(&a.avg)));
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for f in &faces {
        for (x, y) in f.p {
            bounds[0] = bounds[0].min(x);
            bounds[1] = bounds[1].min(y);
            bounds[2] = bounds[2].max(x);
            bounds[3] = bounds[3].max(y);
        }
    }
    let m = 28.;
    let scale = ((w as f32 - 2. * m) / (bounds[2] - bounds[0]).max(1.))
        .min((h as f32 - 2. * m) / (bounds[3] - bounds[1]).max(1.));
    let ox = (w as f32 - (bounds[2] - bounds[0]) * scale) / 2. - bounds[0] * scale;
    let oy = (h as f32 - (bounds[3] - bounds[1]) * scale) / 2. - bounds[1] * scale;
    let mut img = RgbaImage::from_pixel(w, h, Rgba([18, 22, 29, 255]));
    let mut zb = vec![f32::INFINITY; (w * h) as usize];

    for f in faces {
        let p = f.p.map(|(x, y)| (x * scale + ox, y * scale + oy));
        quad(
            &mut img,
            &mut zb,
            p,
            f.d,
            f.uv,
            f.texture.as_deref(),
            Rgba([f.c[0], f.c[1], f.c[2], f.a]),
        );
    }
    img
}

fn quad(
    img: &mut RgbaImage,
    zb: &mut [f32],
    p: [(f32, f32); 4],
    d: [f32; 4],
    uv: [(f32, f32); 4],
    texture: Option<&RgbaImage>,
    color: Rgba<u8>,
) {
    tri(
        img,
        zb,
        [p[0], p[1], p[2]],
        [d[0], d[1], d[2]],
        [uv[0], uv[1], uv[2]],
        texture,
        color,
    );
    tri(
        img,
        zb,
        [p[0], p[2], p[3]],
        [d[0], d[2], d[3]],
        [uv[0], uv[2], uv[3]],
        texture,
        color,
    );
}

fn tri(
    img: &mut RgbaImage,
    zb: &mut [f32],
    p: [(f32, f32); 3],
    d: [f32; 3],
    uv: [(f32, f32); 3],
    texture: Option<&RgbaImage>,
    color: Rgba<u8>,
) {
    let minx = p.iter().map(|a| a.0).fold(f32::INFINITY, f32::min).floor() as i32;
    let maxx = p
        .iter()
        .map(|a| a.0)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    let miny = p.iter().map(|a| a.1).fold(f32::INFINITY, f32::min).floor() as i32;
    let maxy = p
        .iter()
        .map(|a| a.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    let (x0, y0) = p[0];
    let (x1, y1) = p[1];
    let (x2, y2) = p[2];
    let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
    if den.abs() < 1e-6 {
        return;
    }
    for y in miny.max(0)..=maxy.min(img.height() as i32 - 1) {
        for x in minx.max(0)..=maxx.min(img.width() as i32 - 1) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = ((y1 - y2) * (px - x2) + (x2 - x1) * (py - y2)) / den;
            let b = ((y2 - y0) * (px - x2) + (x0 - x2) * (py - y2)) / den;
            let c = 1. - a - b;
            if a >= -0.001 && b >= -0.001 && c >= -0.001 {
                let dep = a * d[0] + b * d[1] + c * d[2];
                let idx = (y as u32 * img.width() + x as u32) as usize;
                if dep <= zb[idx] + 1e-4 {
                    let sample = if let Some(tex) = texture {
                        let u = (a * uv[0].0 + b * uv[1].0 + c * uv[2].0).clamp(0., 0.99999);
                        let v = (a * uv[0].1 + b * uv[1].1 + c * uv[2].1).clamp(0., 0.99999);
                        let t = tex.get_pixel(
                            (u * tex.width() as f32) as u32,
                            (v * tex.height() as f32) as u32,
                        );
                        Rgba([
                            (t[0] as u16 * color[0] as u16 / 255) as u8,
                            (t[1] as u16 * color[1] as u16 / 255) as u8,
                            (t[2] as u16 * color[2] as u16 / 255) as u8,
                            (t[3] as u16 * color[3] as u16 / 255) as u8,
                        ])
                    } else {
                        color
                    };
                    blend(img, x, y, sample);
                    if sample[3] == 255 {
                        zb[idx] = dep;
                    }
                }
            }
        }
    }
}

fn blend(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    let a = c[3] as u32;
    for i in 0..3 {
        p[i] = ((c[i] as u32 * a + p[i] as u32 * (255 - a)) / 255) as u8;
    }
    p[3] = 255;
}

pub(crate) fn top(world: &World, w: u32, h: u32) -> RgbaImage {
    let mut t = HashMap::new();
    for (&(x, y, z), c) in world {
        let e = t.entry((x, z)).or_insert((i32::MIN, c.color, c.alpha));
        if y >= e.0 {
            *e = (y, c.color, c.alpha);
        }
    }
    let minx = t.keys().map(|p| p.0).min().unwrap_or(0);
    let maxx = t.keys().map(|p| p.0).max().unwrap_or(1);
    let minz = t.keys().map(|p| p.1).min().unwrap_or(0);
    let maxz = t.keys().map(|p| p.1).max().unwrap_or(1);
    let sx = (w as f32 - 32.) / (maxx - minx + 1) as f32;
    let sy = (h as f32 - 32.) / (maxz - minz + 1) as f32;
    let scale = sx.min(sy).max(1.);
    let ox = (w as f32 - (maxx - minx + 1) as f32 * scale) / 2.;
    let oy = (h as f32 - (maxz - minz + 1) as f32 * scale) / 2.;
    let mut im = RgbaImage::from_pixel(w, h, Rgba([18, 22, 29, 255]));
    for ((x, z), (_, c, a)) in t {
        for yy in (oy + (z - minz) as f32 * scale).floor() as i32
            ..(oy + (z - minz + 1) as f32 * scale).ceil() as i32
        {
            for xx in (ox + (x - minx) as f32 * scale).floor() as i32
                ..(ox + (x - minx + 1) as f32 * scale).ceil() as i32
            {
                blend(&mut im, xx, yy, Rgba([c[0], c[1], c[2], a]));
            }
        }
    }
    im
}

pub(crate) fn upper_cutaway_world(world: &World) -> World {
    let miny = world.keys().map(|p| p.1).min().unwrap_or(0);
    let maxy = world.keys().map(|p| p.1).max().unwrap_or(miny);
    let cut = miny + (maxy - miny) * 2 / 3;
    world
        .iter()
        .filter(|((_, y, _), _)| *y < cut)
        .map(|(p, c)| (*p, c.clone()))
        .collect()
}

pub(crate) fn contact(imgs: &[(String, RgbaImage)]) -> RgbaImage {
    let (tw, th, cols) = (640u32, 480u32, 3u32);
    let rows = (imgs.len() as u32 + cols - 1) / cols;
    let mut s = RgbaImage::from_pixel(tw * cols, th * rows, Rgba([13, 16, 22, 255]));
    for (i, (_, im)) in imgs.iter().enumerate() {
        let t = imageops::resize(im, tw - 16, th - 16, imageops::FilterType::Triangle);
        imageops::overlay(
            &mut s,
            &t,
            ((i as u32 % cols) * tw + 8) as i64,
            ((i as u32 / cols) * th + 8) as i64,
        );
    }
    s
}
